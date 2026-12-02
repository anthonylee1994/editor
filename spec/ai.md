# AI

## Decision

This fork has no AI features except fill-in-the-middle (FIM) completion. The
agent, ACP, skills, AI onboarding, model provider, Copilot, edit prediction,
prompt, sandbox, and threads sidebar crates are removed. There is no
`disable_ai` configuration option.

## FIM completion

- Lives in `editor` (`fim.rs`), not a separate crate or provider abstraction.
- Backend: with `ED_FIM_API_KEY` set (picked up from the login shell at
  launch, so it must be `export`ed), DeepSeek's FIM endpoint
  (`/beta/completions`, `prompt` + `suffix`, `deepseek-flash`); without it, a
  local Ollama (`/api/generate` with `suffix`, `qwen2.5-coder:7b`). Ollama's
  OpenAI-compatible `/v1/completions` ignores `suffix`, so it isn't used. URLs
  and models are constants; change them and rebuild. There is no off switch:
  with no key and no Ollama running, curl can't connect and the request is
  dropped silently (other failures are logged).
- `qwen2.5-coder:7b` is the instruct model: after the middle it tends to
  rewrite the suffix and then explain itself in a fenced block. Requests stop
  at ```` ``` ````, and a completion is cut where the suffix's first two
  non-blank lines reappear. The `-base` model is the FIM-trained one.
- There is no HTTP client: requests shell out to `curl` (10s timeout). A key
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
  failures are only logged (unreachable Ollama not even that).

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
