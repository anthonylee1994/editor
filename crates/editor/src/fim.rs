//! Fill-in-the-middle completion: after an edit, the text around the cursor is
//! sent to an OpenAI-compatible `/v1/completions` endpoint (via `curl`, since
//! there is no HTTP client) and the answer is shown as ghost text that Tab
//! accepts.

use std::time::Duration;

use anyhow::Context as _;
use anyhow::Result;
use async_macos::command;
use async_macos::command::Stdio;
use futures::AsyncWriteExt as _;
use gpui::App;
use gpui::Context;
use gpui::Entity;
use gpui::Task;
use gpui::Window;
use language::Buffer;
use multi_buffer::Anchor;
use project::InlayId;
use sum_tree::Bias;
use text::ToOffset as _;

use crate::Editor;
use crate::display_map::Inlay;

const URL: &str = "https://api.deepseek.com/beta/completions";
const MODEL: &str = "deepseek-flash";
/// No key, no requests: unsetting it turns the feature off.
const API_KEY_ENV: &str = "ED_FIM_API_KEY";
const DEBOUNCE: Duration = Duration::from_millis(150);
const PREFIX_BYTES: usize = 6000;
const SUFFIX_BYTES: usize = 2000;
const MAX_TOKENS: u32 = 128;

#[derive(Default)]
pub(crate) struct FimState {
    /// Ghost text and the cursor it was predicted for.
    shown: Option<(Anchor, String)>,
    task: Option<Task<()>>,
}

impl Editor {
    /// Called on every buffer edit: hides the current suggestion and asks again.
    pub(crate) fn refresh_fim(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.clear_fim(cx);
        if !self.mode.is_full() || !self.focus_handle.is_focused(window) || self.read_only(cx) {
            return;
        }
        let Ok(api_key) = std::env::var(API_KEY_ENV) else {
            return;
        };
        self.fim.task = Some(cx.spawn(async move |editor, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            // Read the cursor only now: edits land before the selections move.
            let Ok(Some((cursor, buffer, version, prefix, suffix))) =
                editor.update(cx, |editor, cx| editor.fim_context(cx))
            else {
                return;
            };
            let text = match request(&prefix, &suffix, &api_key).await {
                Ok(text) => text,
                Err(error) => {
                    log::warn!("fim: {error:#}");
                    return;
                }
            };
            if text.is_empty() {
                return;
            }
            editor
                .update(cx, |editor, cx| {
                    let selection = editor.selections.newest_anchor();
                    let still_there = buffer.read(cx).version() == version
                        && editor.selections.count() == 1
                        && selection.start == cursor
                        && selection.end == cursor;
                    if !still_there {
                        return;
                    }
                    editor.splice_inlays(&[], vec![Inlay::fim(cursor, &text)], cx);
                    editor.fim.shown = Some((cursor, text));
                    cx.notify();
                })
                .ok();
        }));
    }

    /// The single empty cursor in a file buffer, with the text before and after it.
    fn fim_context(&self, cx: &App) -> Option<(Anchor, Entity<Buffer>, clock::Global, String, String)> {
        let selection = self.selections.newest_anchor();
        if self.selections.count() != 1 || selection.start != selection.end {
            return None;
        }
        let cursor = selection.head();
        let (buffer, text_cursor) = self.buffer.read(cx).text_anchor_for_position(cursor, cx)?;
        let snapshot = buffer.read(cx).snapshot();
        snapshot.file()?;
        let offset = text_cursor.to_offset(&snapshot);
        let prefix_start = snapshot.clip_offset(offset.saturating_sub(PREFIX_BYTES), Bias::Right);
        let suffix_end = snapshot.clip_offset((offset + SUFFIX_BYTES).min(snapshot.len()), Bias::Left);
        let prefix = snapshot.text_for_range(prefix_start..offset).collect();
        let suffix = snapshot.text_for_range(offset..suffix_end).collect();
        Some((cursor, buffer, snapshot.version().clone(), prefix, suffix))
    }

    /// Hides the suggestion and drops any pending request. Returns whether one was shown.
    pub(crate) fn clear_fim(&mut self, cx: &mut Context<Self>) -> bool {
        self.fim.task = None;
        if self.fim.shown.take().is_none() {
            return false;
        }
        self.splice_inlays(&[InlayId::Fim], Vec::new(), cx);
        cx.notify();
        true
    }

    /// Hides the suggestion once the cursor leaves the spot it was predicted for.
    pub(crate) fn fim_selections_changed(&mut self, cx: &mut Context<Self>) {
        let Some((anchor, _)) = &self.fim.shown else {
            return;
        };
        let selection = self.selections.newest_anchor();
        if self.selections.count() != 1 || selection.start != *anchor || selection.end != *anchor {
            self.clear_fim(cx);
        }
    }

    /// Inserts the shown suggestion. Returns false when there is none.
    pub(crate) fn accept_fim(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((_, text)) = self.fim.shown.clone() else {
            return false;
        };
        self.clear_fim(cx);
        self.replace_selections(&text, None, window, cx, false);
        true
    }
}

async fn request(prefix: &str, suffix: &str, api_key: &str) -> Result<String> {
    let body = request_body(prefix, suffix);
    // The key goes through stdin (`-H @-`) so it doesn't show up in `ps`.
    let mut child = command::new_command("curl")
        .args(["-sS", "--fail-with-body", "--max-time", "10", "-H", "Content-Type: application/json", "-H", "@-"])
        .arg("--data-raw")
        .arg(body)
        .arg(URL)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdin = child.stdin.take().context("no curl stdin")?;
    stdin.write_all(format!("Authorization: Bearer {api_key}\n").as_bytes()).await?;
    drop(stdin);
    let output = child.output().await?;
    anyhow::ensure!(
        output.status.success(),
        "curl failed: {}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    parse_response(&output.stdout)
}

fn request_body(prefix: &str, suffix: &str) -> String {
    serde_json::json!({
        "model": MODEL,
        "prompt": prefix,
        "suffix": suffix,
        "max_tokens": MAX_TOKENS,
        "temperature": 0,
        "stream": false,
    })
    .to_string()
}

fn parse_response(body: &[u8]) -> Result<String> {
    let json: serde_json::Value = serde_json::from_slice(body)?;
    let text = json["choices"][0]["text"].as_str().context("no choices[0].text in response")?;
    Ok(text.trim_end().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_body_carries_prefix_and_suffix() {
        let body: serde_json::Value = serde_json::from_str(&request_body("fn a() {", "}\n")).unwrap();
        assert_eq!(body["prompt"], "fn a() {");
        assert_eq!(body["suffix"], "}\n");
        assert_eq!(body["model"], MODEL);
    }

    #[test]
    fn parse_response_takes_first_choice_without_trailing_whitespace() {
        let body = br#"{"choices":[{"text":"    1\n  \n"},{"text":"x"}]}"#;
        assert_eq!(parse_response(body).unwrap(), "    1");
        parse_response(br#"{"error":"nope"}"#).unwrap_err();
    }
}
