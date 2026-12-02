//! Next-edit prediction, Cursor Tab style: after an edit, the lines around the
//! cursor and the file's recent edits go to a chat model, which rewrites those
//! lines the way they will look after the next edit. The difference is shown in
//! place (deletions struck through, insertions as ghost text); Tab jumps to it
//! when it is on other lines, then applies it.

use std::fmt::Write as _;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use anyhow::Result;
use async_macos::command;
use async_macos::command::Stdio;
use futures::AsyncWriteExt as _;
use gpui::App;
use gpui::Context;
use gpui::Entity;
use gpui::HighlightStyle;
use gpui::StrikethroughStyle;
use gpui::Task;
use gpui::Window;
use gpui::px;
use language::Buffer;
use multi_buffer::Anchor;
use multi_buffer::ToOffset as _;
use multi_buffer::ToPoint as _;
use project::InlayId;
use rope::Point;
use sum_tree::Bias;

use crate::Editor;
use crate::SelectionEffects;
use crate::display_map::HighlightKey;
use crate::display_map::Inlay;
use crate::display_map::InlayHighlight;

/// With this set, predictions come from DeepSeek; without, from a local Ollama.
const API_KEY_ENV: &str = "ED_FIM_API_KEY";
const DEEPSEEK_URL: &str = "https://api.deepseek.com/chat/completions";
const DEEPSEEK_MODEL: &str = "deepseek-flash";
const OLLAMA_URL: &str = "http://localhost:11434/v1/chat/completions";
const OLLAMA_MODEL: &str = "qwen2.5-coder:7b";
/// curl's "couldn't connect": Ollama isn't running, which isn't worth a log line per keystroke.
const CURL_COULDNT_CONNECT: i32 = 7;
const DEBOUNCE: Duration = Duration::from_millis(150);
/// The region the model may rewrite, around the cursor row.
const ROWS_ABOVE: u32 = 5;
const ROWS_BELOW: u32 = 10;
const CONTEXT_BEFORE_BYTES: usize = 4000;
const CONTEXT_AFTER_BYTES: usize = 1500;
/// Past this, the edit history restarts from the current text.
const HISTORY_BYTES: usize = 3000;
const MAX_TOKENS: u32 = 1024;
const CURSOR_MARKER: &str = "<|user_cursor|>";
const SYSTEM_PROMPT: &str = "You predict the next edit a programmer will make. You get their recent edits \
as diffs and a file excerpt; <|user_cursor|> marks the cursor. Rewrite the text inside <editable_region> the \
way it will look after the programmer's next edit: complete what they are typing, and carry a change they \
started (a rename, a new parameter, a repeated pattern) through the region. Change only what you are \
confident about; if nothing should change, return the region unchanged. Reply with only the new region \
text: no tags, no cursor marker, no code fences, no explanations.";

#[derive(Default)]
pub(crate) struct NextEditState {
    shown: Option<Prediction>,
    task: Option<Task<()>>,
    /// The buffer as it was when the edit history starts.
    history_base: Option<text::BufferSnapshot>,
}

struct Prediction {
    /// The rewritten region: the prediction survives cursor moves inside it.
    region: Range<Anchor>,
    edits: Vec<(Range<Anchor>, Arc<str>)>,
}

struct Request {
    cursor: Anchor,
    buffer: Entity<Buffer>,
    version: clock::Global,
    region: Range<usize>,
    region_text: String,
    prompt: String,
}

impl Editor {
    /// Called on every buffer edit: hides the current prediction and asks again.
    pub(crate) fn refresh_next_edit(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.clear_next_edit(cx);
        if !self.mode.is_full() || !self.focus_handle.is_focused(window) || self.read_only(cx) {
            return;
        }
        let backend = Backend::new(std::env::var(API_KEY_ENV).ok());
        self.next_edit.task = Some(cx.spawn(async move |editor, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            // Read the cursor only now: edits land before the selections move.
            let Ok(Some(request)) = editor.update(cx, |editor, cx| editor.next_edit_request(cx)) else {
                return;
            };
            let new_region = match fetch(&request.prompt, &backend).await {
                Ok(Some(text)) => text,
                Ok(None) => return,
                Err(error) => {
                    log::warn!("next edit: {error:#}");
                    return;
                }
            };
            editor.update(cx, |editor, cx| editor.show_next_edit(request, &new_region, cx)).ok();
        }));
    }

    /// The prompt for the single empty cursor in a file buffer.
    fn next_edit_request(&mut self, cx: &App) -> Option<Request> {
        let selection = self.selections.newest_anchor();
        if self.selections.count() != 1 || selection.start != selection.end {
            return None;
        }
        let cursor = selection.head();
        let (buffer, text_cursor) = self.buffer.read(cx).text_anchor_for_position(cursor, cx)?;
        let path = buffer.read(cx).file()?.path().as_unix_str().to_owned();
        let text = buffer.read(cx).text_snapshot();

        let base = match self.next_edit.history_base.take() {
            Some(base) if base.buffer_id() == text.buffer_id() => base,
            _ => text.clone(),
        };
        let mut history = edit_history(&base, &text);
        self.next_edit.history_base = Some(if history.len() > HISTORY_BYTES {
            history.truncate(history.floor_char_boundary(HISTORY_BYTES));
            text.clone()
        } else {
            base
        });

        let cursor_offset = text::ToOffset::to_offset(&text_cursor, &text);
        let cursor_row = text.offset_to_point(cursor_offset).row;
        let end_row = (cursor_row + ROWS_BELOW).min(text.max_point().row);
        let region = text.point_to_offset(Point::new(cursor_row.saturating_sub(ROWS_ABOVE), 0))
            ..text.point_to_offset(Point::new(end_row, text.line_len(end_row)));
        let before_start = text.clip_offset(region.start.saturating_sub(CONTEXT_BEFORE_BYTES), Bias::Right);
        let after_end = text.clip_offset((region.end + CONTEXT_AFTER_BYTES).min(text.len()), Bias::Left);
        let region_text: String = text.text_for_range(region.clone()).collect();
        let before: String = text.text_for_range(before_start..region.start).collect();
        let after: String = text.text_for_range(region.end..after_end).collect();
        let prompt = build_prompt(&history, &path, &before, &region_text, cursor_offset - region.start, &after);

        Some(Request { cursor, buffer, version: text.version().clone(), region, region_text, prompt })
    }

    fn show_next_edit(&mut self, request: Request, response: &str, cx: &mut Context<Self>) {
        let selection = self.selections.newest_anchor();
        let still_there = request.buffer.read(cx).version() == request.version
            && self.selections.count() == 1
            && selection.start == request.cursor
            && selection.end == request.cursor;
        if !still_there {
            return;
        }
        let diff = region_diff(&request.region_text, response);
        if diff.is_empty() {
            return;
        }

        let text = request.buffer.read(cx).text_snapshot();
        let multi = self.buffer.read(cx).snapshot(cx);
        let to_multi = |offset: usize, bias: Bias| {
            multi.anchor_in_buffer(if bias == Bias::Left {
                text.anchor_before(offset)
            } else {
                text.anchor_after(offset)
            })
        };
        let mut edits = Vec::new();
        let mut deleted = Vec::new();
        for (range, new_text) in diff {
            let (Some(start), Some(end)) = (
                to_multi(request.region.start + range.start, Bias::Left),
                to_multi(request.region.start + range.end, Bias::Right),
            ) else {
                return;
            };
            if !range.is_empty() {
                deleted.push(start..end);
            }
            edits.push((start..end, new_text));
        }
        let (Some(region_start), Some(region_end)) =
            (to_multi(request.region.start, Bias::Left), to_multi(request.region.end, Bias::Right))
        else {
            return;
        };

        let inlays: Vec<Inlay> = edits
            .iter()
            .enumerate()
            .map(|(ix, (range, new_text))| Inlay::prediction(ix, range.end, new_text))
            .collect();
        // Plain completion at the cursor reads as ghost text; anything else is an edit, shown green.
        let cursor = request.cursor.to_offset(&multi);
        let completion = deleted.is_empty() && edits.len() == 1 && edits[0].0.start.to_offset(&multi) == cursor;
        let inserted = if completion {
            Vec::new()
        } else {
            inlays
                .iter()
                .map(|inlay| InlayHighlight {
                    inlay: inlay.id,
                    inlay_position: inlay.position,
                    range: 0..inlay.text().len(),
                })
                .collect()
        };
        self.splice_inlays(&[], inlays, cx);
        let status = theme::theme().status();
        self.highlight_inlays(
            HighlightKey::Prediction,
            inserted,
            HighlightStyle {
                color: Some(status.created),
                background_color: Some(status.created_background),
                ..Default::default()
            },
            cx,
        );
        self.highlight_text(
            HighlightKey::Prediction,
            deleted,
            HighlightStyle {
                background_color: Some(status.deleted_background),
                strikethrough: Some(StrikethroughStyle { thickness: px(1.), color: Some(status.deleted) }),
                ..Default::default()
            },
            cx,
        );
        self.next_edit.shown = Some(Prediction { region: region_start..region_end, edits });
        cx.notify();
    }

    /// Hides the prediction and drops any pending request. Returns whether one was shown.
    pub(crate) fn clear_next_edit(&mut self, cx: &mut Context<Self>) -> bool {
        self.next_edit.task = None;
        let Some(prediction) = self.next_edit.shown.take() else {
            return false;
        };
        let ids: Vec<InlayId> = (0..prediction.edits.len()).map(InlayId::Prediction).collect();
        self.splice_inlays(&ids, Vec::new(), cx);
        self.clear_highlights(HighlightKey::Prediction, cx);
        cx.notify();
        true
    }

    /// Hides the prediction once the cursor leaves the region it rewrites.
    pub(crate) fn next_edit_selections_changed(&mut self, cx: &mut Context<Self>) {
        let Some(prediction) = &self.next_edit.shown else {
            return;
        };
        let multi = self.buffer.read(cx).snapshot(cx);
        let head = self.selections.newest_anchor().head().to_offset(&multi);
        let inside = self.selections.count() == 1
            && prediction.region.start.to_offset(&multi) <= head
            && head <= prediction.region.end.to_offset(&multi);
        if !inside {
            self.clear_next_edit(cx);
        }
    }

    /// Tab: jumps to the prediction when it is on other rows than the cursor,
    /// else applies it. Returns false when there is none.
    pub(crate) fn accept_next_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(prediction) = &self.next_edit.shown else {
            return false;
        };
        let (Some((first, _)), Some((last, _))) = (prediction.edits.first(), prediction.edits.last()) else {
            return false;
        };
        let multi = self.buffer.read(cx).snapshot(cx);
        let cursor_row = self.selections.newest_anchor().head().to_point(&multi).row;
        let (first_start, last_end) = (first.start, last.end);
        if cursor_row < first_start.to_point(&multi).row || cursor_row > last_end.to_point(&multi).row {
            self.change_selections(SelectionEffects::default(), window, cx, |s| {
                s.select_anchor_ranges([first_start..first_start]);
            });
            return true;
        }
        let edits = prediction.edits.clone();
        self.clear_next_edit(cx);
        self.buffer.update(cx, |buffer, cx| buffer.edit(edits, None, cx));
        // `last_end` is right-biased, so it now sits after the inserted text.
        self.change_selections(SelectionEffects::default(), window, cx, |s| {
            s.select_anchor_ranges([last_end..last_end]);
        });
        true
    }
}

/// Each edit since `base`, as whole old and new lines.
fn edit_history(base: &text::BufferSnapshot, now: &text::BufferSnapshot) -> String {
    let mut out = String::new();
    for edit in now.edits_since::<Point>(base.version()) {
        let old: String = base.text_for_range(whole_lines(base, edit.old.start.row, edit.old.end.row)).collect();
        let new: String = now.text_for_range(whole_lines(now, edit.new.start.row, edit.new.end.row)).collect();
        writeln!(out, "@@ line {}", edit.new.start.row + 1).ok();
        for line in old.lines() {
            writeln!(out, "-{line}").ok();
        }
        for line in new.lines() {
            writeln!(out, "+{line}").ok();
        }
    }
    out
}

fn whole_lines(text: &text::BufferSnapshot, start_row: u32, end_row: u32) -> Range<Point> {
    Point::new(start_row, 0)..Point::new(end_row, text.line_len(end_row))
}

fn build_prompt(history: &str, path: &str, before: &str, region: &str, cursor: usize, after: &str) -> String {
    let mut prompt = String::new();
    if !history.is_empty() {
        write!(prompt, "<edit_history>\n{history}</edit_history>\n").ok();
    }
    let (region_before, region_after) = region.split_at(cursor);
    write!(
        prompt,
        "<file path=\"{path}\">\n{before}<editable_region>\n{region_before}{CURSOR_MARKER}{region_after}\n</editable_region>{after}\n</file>"
    )
    .ok();
    prompt
}

/// Edits turning `region` into the model's rewrite, in `region` offsets.
/// Trailing newlines are left alone: models drop or add them at will.
fn region_diff(region: &str, response: &str) -> Vec<(Range<usize>, Arc<str>)> {
    let new = clean_response(region, response);
    language::text_diff(region.trim_end_matches('\n'), new.trim_end_matches('\n'))
}

/// The model's rewrite of `region`, without the wrapping it was told not to add.
fn clean_response(region: &str, response: &str) -> String {
    let mut text = response.replace(CURSOR_MARKER, "");
    let fenced = text.starts_with("```") && text.trim_end().ends_with("```");
    if fenced {
        let body_start = text.find('\n').map_or(text.len(), |ix| ix + 1);
        let body_end = text.trim_end().len() - 3;
        text = text[body_start..body_end.max(body_start)].to_owned();
    }
    for tag in ["<editable_region>\n", "<editable_region>", "\n</editable_region>", "</editable_region>"] {
        text = text.replace(tag, "");
    }
    if text.starts_with('\n') && !region.starts_with('\n') {
        text.remove(0);
    }
    text
}

struct Backend {
    url: &'static str,
    model: &'static str,
    api_key: Option<String>,
}

impl Backend {
    fn new(api_key: Option<String>) -> Self {
        match api_key {
            Some(api_key) => Self { url: DEEPSEEK_URL, model: DEEPSEEK_MODEL, api_key: Some(api_key) },
            None => Self { url: OLLAMA_URL, model: OLLAMA_MODEL, api_key: None },
        }
    }
}

/// The model's reply, or `None` when the backend isn't reachable.
async fn fetch(prompt: &str, backend: &Backend) -> Result<Option<String>> {
    let mut curl = command::new_command("curl");
    curl.args(["-sS", "--fail-with-body", "--max-time", "10", "-H", "Content-Type: application/json"])
        .arg("--data-raw")
        .arg(request_body(prompt, backend.model))
        .arg(backend.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if backend.api_key.is_some() {
        // The key goes through stdin so it doesn't show up in `ps`.
        curl.args(["-H", "@-"]);
    }
    let mut child = curl.spawn()?;
    let mut stdin = child.stdin.take().context("no curl stdin")?;
    if let Some(api_key) = &backend.api_key {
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
    parse_response(&output.stdout).map(Some)
}

fn request_body(prompt: &str, model: &str) -> String {
    serde_json::json!({
        "model": model,
        "messages": [
            { "role": "system", "content": SYSTEM_PROMPT },
            { "role": "user", "content": prompt },
        ],
        "max_tokens": MAX_TOKENS,
        "temperature": 0,
        "stream": false,
        // Reasoning triples DeepSeek's latency for no gain on this task; Ollama ignores it.
        "thinking": { "type": "disabled" },
    })
    .to_string()
}

fn parse_response(body: &[u8]) -> Result<String> {
    let json: serde_json::Value = serde_json::from_slice(body)?;
    let choice = &json["choices"][0];
    // A cut-off rewrite would read as deleting the rest of the region.
    anyhow::ensure!(choice["finish_reason"] == "stop", "unfinished response: {}", choice["finish_reason"]);
    Ok(choice["message"]["content"].as_str().context("no message content in response")?.to_owned())
}

#[cfg(test)]
mod tests {
    use text::BufferId;

    use super::*;

    #[test]
    fn edit_history_lists_whole_changed_lines() {
        let mut buffer = text::Buffer::new(BufferId::new(1).unwrap(), "fn area(w: f64) {\n    w\n}\n");
        let base = buffer.snapshot().clone();
        buffer.edit([(8..9, "width")]);
        assert_eq!(edit_history(&base, buffer.snapshot()), "@@ line 1\n-fn area(w: f64) {\n+fn area(width: f64) {\n");
        assert_eq!(edit_history(buffer.snapshot(), buffer.snapshot()), "");
    }

    #[test]
    fn build_prompt_marks_cursor_inside_region() {
        let prompt = build_prompt("@@ line 1\n-a\n+b\n", "src/a.rs", "// head\n", "let x = 1;", 4, "\n// tail");
        assert_eq!(
            prompt,
            "<edit_history>\n@@ line 1\n-a\n+b\n</edit_history>\n<file path=\"src/a.rs\">\n// head\n\
             <editable_region>\nlet <|user_cursor|>x = 1;\n</editable_region>\n// tail\n</file>"
        );
        assert!(!build_prompt("", "a", "", "x", 0, "").contains("edit_history"));
    }

    #[test]
    fn clean_response_strips_wrapping() {
        assert_eq!(clean_response("a\nb", "a<|user_cursor|>\nb"), "a\nb");
        assert_eq!(clean_response("a\nb", "```rust\na\nc\n```\n"), "a\nc\n");
        assert_eq!(clean_response("a", "<editable_region>\nab\n</editable_region>"), "ab");
        assert_eq!(clean_response("\na", "\nab"), "\nab");
    }

    #[test]
    fn region_diff_ignores_trailing_newlines() {
        assert!(region_diff("fn a() {\n    w\n}\n", "fn a() {\n    w\n}").is_empty());
        assert!(region_diff("x\n}", "x\n}\n\n").is_empty());
        let edits = region_diff("(w: u8) {\n    w\n}\n", "(width: u8) {\n    width\n}");
        let applied = edits.iter().rev().fold("(w: u8) {\n    w\n}\n".to_owned(), |mut text, (range, new)| {
            text.replace_range(range.clone(), new);
            text
        });
        assert_eq!(applied, "(width: u8) {\n    width\n}\n");
    }

    #[test]
    fn request_body_disables_thinking() {
        let body: serde_json::Value = serde_json::from_str(&request_body("p", "m")).unwrap();
        assert_eq!(body["messages"][1]["content"], "p");
        assert_eq!(body["thinking"]["type"], "disabled");
        assert_eq!(body["model"], "m");
    }

    #[test]
    fn backend_is_deepseek_with_a_key_else_local_ollama() {
        let deepseek = Backend::new(Some("k".to_owned()));
        assert_eq!(
            (deepseek.url, deepseek.model, deepseek.api_key.as_deref()),
            (DEEPSEEK_URL, DEEPSEEK_MODEL, Some("k"))
        );
        let ollama = Backend::new(None);
        assert_eq!((ollama.url, ollama.model, ollama.api_key), (OLLAMA_URL, OLLAMA_MODEL, None));
    }

    #[test]
    fn parse_response_requires_a_finished_message() {
        let done = br#"{"choices":[{"finish_reason":"stop","message":{"content":"  x\n"}}]}"#;
        assert_eq!(parse_response(done).unwrap(), "  x\n");
        parse_response(br#"{"choices":[{"finish_reason":"length","message":{"content":"x"}}]}"#).unwrap_err();
    }
}
