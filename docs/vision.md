# lexn — vision

Modern Rust editor with **classic Lexicon UX** (Lotus menus, F-keys, multi-window, pocket, linear/rect blocks, box drawing) and a **21st-century document model**.

## Style stack

`ThemeDefault → Syntax → DocumentMarkup → Selection/Search`

- Rope text + durable markup spans (`.lex` / manual)
- Ephemeral syntax spans from `Highlighter` (viewport query, full-doc incremental parse)
- Gutter is screen-only: line/paragraph numbers and git markers (git compares the saved file with the index)

## Binary / crates

crates.io: `lexicon-neo` only (default binary `lexn`, optional `lexnm` Mini build). Workspace: `lexn-core` · `lexn-tui` · `lexn-highlight` · `lexn-io` · `lexn-i18n` (`publish = false`)

## Themes

Built-ins: `lexicon-blue`, `helix-dark`, `solarized-dark`, `solarized-light`, `gruvbox-dark`, `catppuccin-mocha`, `nord`.

Custom: JSON files under `themes/` or `--theme path.json`.

## CLI UX

Bare `lexn` on a TTY opens the TUI. Help only via `-h` / `--help` / `-?`. Pipes fill an untitled buffer. Details: [cli-ux.md](cli-ux.md).
