# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.3] — 2026-12-09

### Security
- Updated `serde_json` to 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650)

### Added
- `lexnm` is in the Homebrew tap for Linux: `brew install max-ramas/tap/lexnm`

## [0.4.2] — 2026-12-06

### Added
- Support links (Boosty, Ko-fi) in the README and in Help → About

## [0.4.1] — 2026-12-02

### Fixed
- Markdown horizontal rules and table borders use the current theme’s normal text and background colors instead of filled panel-title colors, in both Markdown view and Quick Look

### Changed
- Minimum Rust version is now 1.90 to match locked dependencies; CI checks full and Mini workspace/package builds on that toolchain
- Align English/Russian documentation with current behavior and supported builds; remove the obsolete early-beta designation
- Correct terminal-editor comparisons, keymap details, shell lifecycle, clipboard requirements and recovery/save/search limitations

## [0.4.0] — 2026-12-01

### Added
- Symbol and emoji picker (`Ctrl+K ;` or the Text menu): search by short names such as `:check` or `:rocket` and insert at the cursor
- Box drawing with arrows: `Alt+arrows` single and `Alt+Shift+arrows` double lines with automatic corners and junctions, a pen / eraser on `Tab`, and a Block menu item
- Markdown table editing: `Tab` / `Shift+Tab` between cells, alignment by screen width, insert and delete rows and columns (`Ctrl+K` then `Tab`, `↓`, `→`, `Backspace` or `Delete`; also in the Text menu)
- Close the active document: `Ctrl+W`, File / Window menu, or `[×]` in the menu bar; unsaved changes are asked about, and the next open document is shown

### Fixed
- Box drawing (`Ctrl+K O`): plain `-`, `|`, `+` next to a stroke are no longer rewritten, the cursor stays on a character boundary, welded lines keep their arms, and one stroke is one undo step
- Tables: soft wrap no longer breaks table rows (they pan sideways instead); Markdown view and Quick Look draw them as an aligned grid
- Emoji, CJK and combining marks take their real width in wrapping, cursor placement, mouse clicks, scrolling and up / down movement; tabs show as a blank cell

## [0.3.0] — 2026-12-01

### Added
- `lexnm` (Lexicon Neo Mini): a static musl build of about 2 MB for Alpine and Docker (Linux x86_64 / aarch64) with a built-in lightweight highlighter; `--check-update` there uses the system `curl` or `wget` ([docs/mini.md](docs/mini.md)). It is its own product on the update center
- README: download links to the update center

### Changed
- The `.lex` code pages (CP866, Windows-1251) are built in instead of coming from `encoding_rs`; same results, smaller binary
- Release manifests on GitHub are named by product: `release.lexn.json`, `release.lexnm.json`

## [0.2.0] — 2026-11-30

### Added
- `lexn --check-update`: asks the RMS update center for a newer release and verifies its signature (never runs on its own; `LEXN_NO_UPDATE_CHECK=1` disables it)
- `.lex` encoding choice: on Save as, reopen / convert (`Ctrl+K N`), `--encoding`
- Crash recovery of unsaved buffers; terminal restored after a panic; SIGHUP / SIGTERM handled
- Confirmation before overwriting files changed outside lexn, on Save as, copy / move, and project replace
- Branded `--help` and `--version`
- `SECURITY.md`

### Changed
- Case-insensitive search works for any alphabet, not only ASCII
- Project replace covers every matching file (the 200-hit limit is for the list only)
- Sessions are stored in `~/.config/lexn/sessions/`, no longer in `<project>/.lexn/`
- Toggle execute bit moved to `Ctrl+K I` (`Ctrl+K X` was already "pocket cut")
- Release workflow: pinned actions and tools, `--locked` builds, dependency audit, signed manifest only for complete builds
- The macOS binary and `.pkg` are signed with a Developer ID and notarized

### Fixed
- `.lex`: no `&#NNNN;` text on save; literal 0xFF read correctly; a `.bak` is kept when unknown commands would be lost
- `.lex`: short UTF-8 Cyrillic documents are no longer detected as CP866
- File manager and project search work after opening a file by a relative path inside a git repository
- Saving keeps hard links and, where permitted, the file owner
- Git markers no longer run repository clean filters
- `--theme` / `--lang` win over a restored session; files beyond the 10-buffer limit are reported
- Saving keeps file permissions and symlinks, and never removes the original before the new content is in place
- File manager: copying a file onto itself no longer empties it; copying a folder into itself is refused; symlinks stay symlinks and failures are reported
- `lexn newfile.md` opens an empty buffer instead of failing
- Find next works with non-ASCII matches; restoring a cursor never lands inside a character
- Project replace treats relative and absolute paths of one file as the same open buffer
- `cargo binstall` on Windows downloads the `.zip`

### Security
- Git markers and diff no longer run programs configured by the repository (`core.fsmonitor`, external diff, textconv)
- The temporary shell directory for Ctrl+O is owner-only and never reused

## [0.1.1] — 2026-11-30

### Added
- Release assets match Memory: `.deb` / `.rpm` / macOS `.pkg` / Windows `.msi` alongside portable archives

### Changed
- crates.io publishes **only** `lexicon-neo` (Memory-style flatten); workspace crates stay `publish = false`
- Yanked mistaken multi-crate 0.1.0 uploads (`lexicon-neo-*`, `lexn-i18n`)

## [0.1.0] — 2026-11-30

### Added
- Lexicon-style TUI: Lotus menu, F-bar layers, dual modern/Lexicon keymap
- Rope document, undo/redo, linear/rect blocks, pocket, box-draw with auto-join
- Themes, gutter + git markers, tree-sitter syntax (incremental `tree.edit`); Swift highlighter
- Dialogs: find / replace / save-as / goto / dirty-quit confirm; pick-list mouse + wheel
- Project explorer (tree + fuzzy), Quick Look, open-warn for large/image/binary
- FM ops: mark / copy / rename / mkdir / delete; dir size; sort; Quick Look scroll without PgUp
- **Ctrl+O** shell suspend/resume (MC/FAR); Select all (Ctrl+A)
- Soft wrap, Markdown / markup chords, paragraph align + reflow
- Project grep + replace; wiki backlinks/tags panel; `[[wikilink]]` follow
- Multi-cursor (Ctrl+Alt+↓) and multi-match select (Ctrl+D); grouped undo
- Sessions: restore files / cursors / scroll / theme / lang / split / per-file view flags
- Diff vs git HEAD (`Ctrl+K D`); hex view (`Ctrl+K H`); macro record/play
- Theme editor (`Ctrl+K Y`); Help overlay (F1) separate from About
- Clipboard: OSC 52 + native write (incl. Windows PowerShell)
- `.lex` codec with CP866/UTF-8 auto-detect; `lexn --to-md`
- UI language picker (en / ru); theme picker over built-ins
- CI: multi-arch release artifacts; crates.io publish; Homebrew tap; update-center `release.json`
- README (EN) + `README.ru.md` language switcher

### Fixed
- Lotus dropdown under FM panels; wheel/menu/editor scroll edge cases; pick-list mouse
- Help (F1) key coverage; menu bar overflow on narrow terminals

### Changed
- Status bar path shortening; no UI locale chip; soft wrap near top of View menu
- Install via `cargo install lexicon-neo`, `cargo binstall lexicon-neo`, `brew tap max-ramas/tap && brew install lexn`

### License
- AGPL-3.0-only

[Unreleased]: https://github.com/max-ramas/lexicon-neo/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/max-ramas/lexicon-neo/releases/tag/v0.4.0
[0.3.0]: https://github.com/max-ramas/lexicon-neo/releases/tag/v0.3.0
[0.2.0]: https://github.com/max-ramas/lexicon-neo/releases/tag/v0.2.0
[0.1.1]: https://github.com/max-ramas/lexicon-neo/releases/tag/v0.1.1
[0.1.0]: https://github.com/max-ramas/lexicon-neo/releases/tag/v0.1.0
