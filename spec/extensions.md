# Extensions and WebAssembly

## Decision

No extension system or WebAssembly build target. The editor runs natively on
macOS.

## Behaviour

- Languages, grammars, and language servers come only from built-in code and
  user settings/files. Snippets come only from built-in code; the theme is the
  built-in Darcula theme (always dark) (see `theme.md`). The user config
  `themes/` folder is never read or watched.
- There are no icon themes: no `icon_theme` setting, selector, or menu item.
  File/folder/chevron icons are one hardcoded set (`file_icons` crate).
  File and folder icons are a subset of Material Icon Theme (MIT,
  `assets/icons/material/`, licence alongside), drawn in their own colours:
  `ui::Icon::from_path` renders `icons/material/` paths with `img()` instead
  of the monochrome `svg()` mask, so the icon colour (e.g. muted) does not
  apply to them. The default file/folder/folder-open SVGs come from the
  built VSIX (Material's default `#90a4ae`). File types Material
  has no icon for (KDL, Metal, Roc, SurrealQL, Vyper, WGSL, `.bak`, ...) use
  the default file icon. Chevrons stay monochrome (`assets/icons/file_icons/`).
- Named folders use Material's specific folder icons (closed and open SVGs
  from the built VSIX, whose open and recoloured variants are generated at
  build time upstream). `file_icons/src/folder_names.rs` is generated from the
  VSIX manifest (`folderNames`) and keeps only base names; the `.x`, `_x`,
  `-x` and `__x__` variants Material adds are expanded at load. Matching is
  case-insensitive, and a name that misses is tried as `parent/name` (e.g.
  `.github/workflows`). Root folders and icon-pack-specific folders (Angular,
  NgRx, Redux, ...) use what the default manifest gives, no root icon.
- Tree-sitter grammars are native only; Wasm grammars cannot be loaded.
- The standalone VS Code theme importer is removed; this fork does not provide
  a theme conversion tool.
- Extension crates, host proxies, builders, adapters, settings, and remote
  install/sync messages are removed.
- No Extensions page, menu item, keybinding, or install/update status.
- No browser backend, Wasm worker scheduler, or direct Wasm runtime/tooling
  dependencies. Native scheduling and timing use operating-system threads and clocks.
- Third-party dependencies may retain unused Wasm/WASI target entries in
  `Cargo.lock`; these are not built for supported targets.

## Build requirements

- Native builds need a Rust toolchain and the target platform's SDK/C toolchain.
- macOS Metal shaders compile at app startup; the Xcode Metal toolchain is not required.
