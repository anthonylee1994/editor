# AI

## Decision

This fork has no AI features except next-edit prediction. The
agent, ACP, skills, AI onboarding, model provider, Copilot, edit prediction,
prompt, sandbox, and threads sidebar crates are removed. There is no
`disable_ai` configuration option.

## Next-edit prediction (Cursor Tab style)

- Lives in `editor` (`next_edit.rs`), not a separate crate or provider
  abstraction. It replaced the earlier FIM completion: rewriting the lines
  around the cursor covers plain completion too.
- Backend: an OpenAI-compatible `/chat/completions` endpoint. With
  `ED_FIM_API_KEY` set (name kept from the FIM version; picked up from the
  login shell at launch, so it must be `export`ed) it is DeepSeek
  (`deepseek-flash`, thinking disabled: reasoning tripled latency for no
  gain); without it, a local Ollama (`localhost:11434`, `qwen2.5-coder:7b`,
  ~0.4s warm). URLs, models and the prompt are constants; change them and
  rebuild. There is no off switch: with no key and no Ollama running, curl
  can't connect and the request is dropped silently (only other failures are
  logged).
- No HTTP client: requests shell out to `curl` (10s timeout). A key goes in
  via stdin (`-H @-`) so it isn't visible in `ps`; the prompt is an argument.
- Trigger: any buffer edit in a focused, writable, full-mode editor on a file,
  with one empty cursor. Debounced 150ms; the cursor is read after the
  debounce.
- Prompt: the file's edits since a per-editor history base (whole changed
  lines, old and new, capped at 3000 bytes, after which the base restarts at
  the current text), ~4000 bytes before and ~1500 after, and an editable
  region of 5 rows above to 10 below the cursor with a cursor marker. The
  model returns the region as it will look after the next edit.
- The rewrite is applied only if the response finished (`finish_reason` is
  `stop`: a cut-off rewrite would read as deleting the rest), and the buffer
  and cursor haven't changed since the request. It is word-diffed against the
  region, ignoring trailing newlines (models add or drop them).
- Display, in place: deleted text gets a red background and strikethrough;
  inserted text is inlays (`InlayId::Prediction`), green on a green
  background, except a plain completion (one insertion at the cursor), which
  is half-opacity placeholder-coloured ghost text.
- Tab (after snippet tabstops): if the cursor row is outside the rows the
  edits span, it jumps to the first edit; otherwise it applies all edits as
  one buffer edit, verbatim, and puts the cursor after the last one. With
  nothing shown Tab indents as usual. Applying is an edit, so the next
  prediction is requested.
- The prediction stays while the cursor moves inside the region. Escape,
  leaving the region, editing, or blurring the editor hides it and cancels the
  pending request (killing `curl`).
- No partial accept, typing-through, "Tab to jump" hint, cross-file edits or
  predictions on cursor moves alone; failures are only logged.

## Behaviour

- No agent panels, threads sidebar, AI settings pages, AI onboarding, inline
  assist, commit-message generation, or multi-location edit predictions.
- No agent registry, agent servers, MCP context servers, model providers, or AI
  network initialization.
- No agent-only leftovers: no git checkpoints, diff review comments ("Send
  Review to Agent"), agent font settings (`agent_ui_font_*`,
  `agent_buffer_font_*`), or embedded/read-only terminal views.
- AI actions and default keybindings are removed. Legacy AI bindings cannot
  shadow normal editor bindings.
- Language-server completions, code actions, diagnostics, Git tools, and
  terminals remain available.
