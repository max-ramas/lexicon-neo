# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Ctrl+O** / File → Shell…: suspend TUI, spawn interactive `$SHELL` (`LEXN_ACTIVE=1`), restore on `exit` / Ctrl+D; refresh FM + reload clean buffers (warn if dirty changed on disk)
- File manager ops: **Insert** / **Ctrl+T** mark; **F5** copy, **F6** rename/move, **F7** mkdir, **F8** delete (confirm); Attr/chmod stays on **Ctrl+A** / Ctrl+K A
- FM: Space on a directory measures size + lists children; status shows mtime; **Ctrl+F3** cycles sort (name/size/date); Quick Look scroll via ↑↓ when focused (⌥/⌃↑↓ page) — no PgUp/Dn required on Mac
- **Ctrl/Cmd+A** Select all in the editor (Edit menu); FM Ctrl+A remains chmod
- Soft wrap (View → Soft wrap / **Alt+Z**): editor + Markdown view; gutter numbers paragraphs only; word-preferring breaks; status `wrap` / `nowrap`
- Status bar: dynamic path shortening so chrome statuses always fit; dirty `*` next to the path
- Mouse: Lotus menu title hit-ranges + dropdown activate; F1–F10 strip clicks (current Alt/Shift layer); wheel scroll in Help, wiki, grep, diff, Quick Look, Markdown view, and editor
- Horizontal cursor follow when wrap is off (`scroll_x`, scrolloff = 2)
- File manager focus chrome: active panel double+bold Border; inactive dim theme Border; click/scroll Quick Look focuses the right panel
- Markdown / markup chords: Ctrl/Cmd+B/I/U/\`; Alt+F1–F4; Tab ≠ italic at beginning of line
- Paragraph align + reflow (shared + classic Alt/Ctrl+F chords); keymap profile picker (`modern` \| `classic`)
- Atomic save (`write_atomic`); project replace updates open buffers without clobbering dirty text
- Multi-cursor edits share one grouped undo/redo step
- Undo/Redo: Ctrl/Cmd+Z, Ctrl/Cmd+Y, Ctrl/Cmd+Shift+Z (⌘ treated as Control in the keymap)

### Added
- File manager directory navigation: `..` row, Enter enters folder, ← / Backspace go up (cursor returns to the folder left); → expands tree
- Permissions: FM **F5** / **Ctrl+A** / File → Permissions… / **Ctrl+K A** (octal chmod); **Ctrl+X** / **Ctrl+K X** toggles execute (+x/−x) for scripts
- I/O errors surface as clear status text (`permission denied`, not found, …) on open/save/chmod; project-replace reports failed files instead of silent skip

### Fixed
- Lotus dropdown painted under File Manager / panels (View → Soft wrap and other items looked missing/clipped in FM)
- Trackpad/wheel scroll direction inverted vs natural expectation
- Wheel: standard direction again; open Lotus menu scrolls the menu (not the buffer); editor wheel can scroll the full document (no longer stuck near the caret / ~viewport height)
- Menu wheel: pass item count (not delta) into `up_n`/`down_n`; list direction matches trackpad feel
- Pick-list dialogs (language / theme / keymap): mouse select + wheel; click outside dismisses
- Help (F1): filled gaps (Home/End, Ctrl+N/P, Ctrl+K O/U, wiki panel, FM Ctrl+X, …)
- Menu bar overflow on narrow terminals: compact separators; RU «Блок» instead of «Фрагмент»

### Changed
- Public packaging: multi-arch GH Releases, crates.io publish order, Homebrew tap `lexn`, RMS update-center product `lexn`
- README: EN primary + `README.ru.md` language switcher; install via `cargo install` / `cargo binstall` / `brew`
- Status bar no longer shows UI locale (`en`/`ru`); file syntax language remains
- Soft wrap moved near the top of the View menu (before Markdown view)
- Release tone documented as early beta / dogfood ([docs/release.md](docs/release.md))

## [0.1.0] — 2026-11-30

### Added
- Lexicon-style TUI: Lotus menu, F-bar layers, dual modern/Lexicon keymap
- Rope document, undo/redo, linear/rect blocks, pocket, box-draw with auto-join
- Themes, gutter + git markers, tree-sitter syntax (incremental `tree.edit`); Swift highlighter
- Dialogs: find / replace / save-as / goto / dirty-quit confirm
- Project explorer (tree + fuzzy), Quick Look, open-warn for large/image/binary
- Project grep + replace; wiki backlinks/tags panel; `[[wikilink]]` follow
- Multi-cursor (Ctrl+Alt+↓) and multi-match select (Ctrl+D)
- Sessions: restore files / cursors / scroll / theme / lang / split / per-file view flags
- Diff vs git HEAD (`Ctrl+K D`); hex view (`Ctrl+K H`); macro record/play (`Ctrl+K R` / `P`)
- Theme editor (`Ctrl+K Y`); Help overlay (F1) separate from About
- Markdown render view; Window menu buffer list (Alt+digit)
- Clipboard: OSC 52 + native write (incl. Windows PowerShell); paste via OS clipboard
- `.lex` codec with CP866/UTF-8 auto-detect; `lexn --to-md`
- Async explorer fuzzy index + wiki vault scan
- UI language picker (en / ru); theme picker over built-ins
- CI: Windows tests; release artifacts for linux / macOS arm64+x64 / Windows zip
- Homebrew install notes: [docs/homebrew.md](docs/homebrew.md)

### License
- AGPL-3.0-only

[Unreleased]: https://github.com/max-ramas/lexicon-neo/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/max-ramas/lexicon-neo/releases/tag/v0.1.0
