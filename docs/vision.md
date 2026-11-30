# lexn — vision

Modern Rust editor with **classic Lexicon UX** (Lotus menus, F-keys, multi-window, pocket, linear/rect blocks, box drawing) and a **21st-century document model**.

## Style stack

`ThemeDefault → Syntax → DocumentMarkup → Selection/Search`

- Rope text + durable markup spans (`.lex` / manual)
- Ephemeral syntax spans from `Highlighter` (viewport query, full-doc incremental parse)
- Gutter is screen-only (line numbers now; git-gutter slot later)

## Binary / crates

`lexicon-neo` (bin `lexn`) · `lexicon-neo-core` · `lexicon-neo-tui` · `lexicon-neo-highlight` · `lexicon-neo-io` · `lexicon-neo-i18n`

## Themes

Built-ins: `lexicon-blue`, `helix-dark`, `solarized-dark`, `solarized-light`, `gruvbox-dark`, `catppuccin-mocha`, `nord`.

Custom: JSON files under `themes/` or `--theme path.json`.

## CLI UX

Bare `lexn` on a TTY opens the TUI. Help only via `-h` / `--help` / `-?`. Pipes fill an untitled buffer. Details: [cli-ux.md](cli-ux.md).
