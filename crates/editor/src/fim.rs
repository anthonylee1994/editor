//! Fill-in-the-middle completion: after an edit, the text around the cursor is
//! sent to DeepSeek's FIM endpoint, or a local Ollama without an API key (via
//! `curl`, since there is no HTTP client), and the answer is shown as ghost
//! text that Tab accepts.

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

/// With this set, completions come from DeepSeek; without, from a local Ollama.
const API_KEY_ENV: &str = "ED_FIM_API_KEY";
const DEEPSEEK_URL: &str = "https://api.deepseek.com/beta/completions";
const DEEPSEEK_MODEL: &str = "deepseek-flash";
/// Ollama's OpenAI-compatible `/v1/completions` ignores `suffix`; `/api/generate` fills the model's FIM template.
const OLLAMA_URL: &str = "http://localhost:11434/api/generate";
const OLLAMA_MODEL: &str = "qwen2.5-coder:7b";
/// curl's "couldn't connect": Ollama isn't running, which isn't worth a log line per keystroke.
const CURL_COULDNT_CONNECT: i32 = 7;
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
        let backend = Backend::new(std::env::var(API_KEY_ENV).ok());
        self.fim.task = Some(cx.spawn(async move |editor, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            // Read the cursor only now: edits land before the selections move.
            let Ok(Some((cursor, buffer, version, prefix, suffix))) =
                editor.update(cx, |editor, cx| editor.fim_context(cx))
            else {
                return;
            };
            let text = match request(&prefix, &suffix, &backend).await {
                Ok(Some(text)) => text,
                Ok(None) => return,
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

enum Backend {
    DeepSeek { api_key: String },
    Ollama,
}

impl Backend {
    fn new(api_key: Option<String>) -> Self {
        api_key.map_or(Self::Ollama, |api_key| Self::DeepSeek { api_key })
    }

    const fn url(&self) -> &'static str {
        match self {
            Self::DeepSeek { .. } => DEEPSEEK_URL,
            Self::Ollama => OLLAMA_URL,
        }
    }

    fn body(&self, prefix: &str, suffix: &str) -> String {
        match self {
            Self::DeepSeek { .. } => serde_json::json!({
                "model": DEEPSEEK_MODEL,
                "prompt": prefix,
                "suffix": suffix,
                "max_tokens": MAX_TOKENS,
                "temperature": 0,
                "stream": false,
            }),
            Self::Ollama => serde_json::json!({
                "model": OLLAMA_MODEL,
                "prompt": prefix,
                "suffix": suffix,
                "stream": false,
                // Instruct models tend to follow the code with a fenced explanation.
                "options": { "num_predict": MAX_TOKENS, "temperature": 0, "stop": ["```"] },
            }),
        }
        .to_string()
    }

    fn parse(&self, body: &[u8]) -> Result<String> {
        let json: serde_json::Value = serde_json::from_slice(body)?;
        let text = match self {
            Self::DeepSeek { .. } => json["choices"][0]["text"].as_str().context("no choices[0].text in response")?,
            Self::Ollama => json["response"].as_str().context("no response in response")?,
        };
        Ok(text.to_owned())
    }
}

/// The completion, or `None` when the backend isn't reachable.
async fn request(prefix: &str, suffix: &str, backend: &Backend) -> Result<Option<String>> {
    let mut curl = command::new_command("curl");
    curl.args(["-sS", "--fail-with-body", "--max-time", "10", "-H", "Content-Type: application/json"])
        .arg("--data-raw")
        .arg(backend.body(prefix, suffix))
        .arg(backend.url())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Backend::DeepSeek { .. } = backend {
        // The key goes through stdin so it doesn't show up in `ps`.
        curl.args(["-H", "@-"]);
    }
    let mut child = curl.spawn()?;
    let mut stdin = child.stdin.take().context("no curl stdin")?;
    if let Backend::DeepSeek { api_key } = backend {
        stdin.write_all(format!("Authorization: Bearer {api_key}\n").as_bytes()).await?;
    }
    drop(stdin);
    let output = child.output().await?;
    if output.status.code() == Some(CURL_COULDNT_CONNECT) {
        return Ok(None);
    }
    anyhow::ensure!(
        output.status.success(),
        "curl failed: {}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let text = backend.parse(&output.stdout)?;
    Ok(Some(cut_suffix_echo(&text, suffix).trim_end().to_owned()))
}

/// Models (instruct ones especially) often go on to write the suffix again
/// after the middle: cut where the suffix's first two non-blank lines reappear.
fn cut_suffix_echo<'a>(text: &'a str, suffix: &str) -> &'a str {
    let mut end = 0;
    let mut non_blank = 0;
    for line in suffix.split_inclusive('\n') {
        end += line.len();
        if !line.trim().is_empty() {
            non_blank += 1;
            if non_blank == 2 {
                break;
            }
        }
    }
    let probe = suffix[..end].trim_end();
    if probe.trim().is_empty() {
        return text;
    }
    text.find(probe).map_or(text, |ix| &text[..ix])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_is_deepseek_with_a_key_else_local_ollama() {
        assert!(matches!(Backend::new(Some("k".to_owned())), Backend::DeepSeek { api_key } if api_key == "k"));
        assert!(matches!(Backend::new(None), Backend::Ollama));
    }

    #[test]
    fn bodies_carry_prefix_and_suffix() {
        for (backend, model) in
            [(Backend::DeepSeek { api_key: String::new() }, DEEPSEEK_MODEL), (Backend::Ollama, OLLAMA_MODEL)]
        {
            let body: serde_json::Value = serde_json::from_str(&backend.body("fn a() {", "}\n")).unwrap();
            assert_eq!(body["prompt"], "fn a() {");
            assert_eq!(body["suffix"], "}\n");
            assert_eq!(body["model"], model);
        }
    }

    #[test]
    fn parse_reads_each_backends_shape() {
        let deepseek = Backend::DeepSeek { api_key: String::new() };
        assert_eq!(deepseek.parse(br#"{"choices":[{"text":" 1\n"},{"text":"x"}]}"#).unwrap(), " 1\n");
        deepseek.parse(br#"{"error":"nope"}"#).unwrap_err();
        assert_eq!(Backend::Ollama.parse(br#"{"response":" 1","done":true}"#).unwrap(), " 1");
        Backend::Ollama.parse(br#"{"error":"nope"}"#).unwrap_err();
    }

    #[test]
    fn cut_suffix_echo_drops_the_rewritten_suffix() {
        let suffix = "\n}\n\nfn main() {\n    run();\n}\n";
        let text = " == 0 {\n        0\n    }\n}\n\nfn main() {\n    run();\n}\n";
        assert_eq!(cut_suffix_echo(text, suffix), " == 0 {\n        0\n    }");
        assert_eq!(cut_suffix_echo(" + 1", suffix), " + 1");
        assert_eq!(cut_suffix_echo(" + 1", "\n\n"), " + 1");
        assert_eq!(cut_suffix_echo(" + 1", ""), " + 1");
    }
}
