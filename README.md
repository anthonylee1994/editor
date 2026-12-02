# Introduction

A code editor forked from zed, only supports MacOS and local development

# Install

```sh
# build locally
./release.sh
./install.sh

# or install a GitHub release (built by pushing an x.y.z tag)
./install.sh x.y.z
```

# Install lsp manually, or it will be run by npx/uvx

```sh
# json, css, html
npm install -g vscode-langservers-extracted
# typescript / javascript: TypeScript 7 (`tsc --lsp`), from the project's node_modules
npm install -D typescript@^7
# lint (js/ts/json/css) and formatting
npm install -D @biomejs/biome

# python
uv tool install ruff
uv tool install ty

# terraform
sudo apt install terraform-ls
```

# AI completion

Ghost-text completion (fill-in-the-middle) appears at the cursor as you type.
Press `tab` to accept, `escape` to dismiss.

Option 1: DeepSeek (used when the key is set)

```sh
# ~/.zshrc — must be exported; the editor reads it from the login shell at launch
export ED_FIM_API_KEY=sk-...
```

Option 2: local Ollama (used when no key is set)

```sh
brew install ollama
ollama serve
ollama pull qwen2.5-coder:7b
```

Nothing else to configure. To change the URL or model, edit the constants in
`crates/editor/src/fim.rs` and rebuild. With no key and no Ollama running,
completion silently does nothing.

# What makes this project agent friendly

- rust + clippy lint  => baseline harness
- agents.md + spec => memory
- my own lint + output why and how to fix => structural / design harness
- control (automation) => let agent use and see states and screenshots, faster feedback, easy to troubleshoot
- e2e test => end to end regression test
