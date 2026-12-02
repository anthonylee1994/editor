# AI

## Decision

This fork has no AI features except fill-in-the-middle (FIM) completion. The
agent, ACP, skills, AI onboarding, model provider, Copilot, edit prediction,
prompt, sandbox, and threads sidebar crates are removed. There is no
`disable_ai` configuration option.

## FIM completion

- Lives in `editor` (`fim.rs`), not a separate crate or provider abstraction.
- Backend: one OpenAI-compatible `/v1/completions` endpoint with
  `prompt` + `suffix` (FIM). URL and model are constants in `fim.rs`
  (DeepSeek beta completions, `deepseek-flash`); change them and rebuild.
- The API key comes from the `ED_FIM_API_KEY` environment variable (picked up
  from the login shell at launch). Unset means no requests: that's the off switch.
- There is no HTTP client: requests shell out to `curl` (10s timeout). The key
  goes in via stdin (`-H @-`) so it isn't visible in `ps`; the prompt is an
  argument.
- Trigger: any buffer edit in a focused, writable, full-mode editor on a file,
  with one empty cursor. Debounced 150ms; the cursor is read after the
  debounce. Context is up to 6000 bytes before and 2000 after the cursor;
  `max_tokens` 128, temperature 0.
- A response is shown only if the buffer is unchanged and the cursor hasn't
  moved since the request. It renders as ghost text in the placeholder colour at half opacity (an
  inlay, `InlayId::Fim`, one per editor) at the cursor.
- Tab inserts it verbatim (no autoindent) after snippet tabstops; with nothing
  shown Tab indents as usual. The insert is itself an edit, so the next
  suggestion is requested. Escape, moving the cursor, editing, or blurring the
  editor hides it and cancels the pending request (killing `curl`).
- No partial (word) accept, no typing-through a suggestion, no status UI;
  failures are only logged.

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
