<div align="center">
🇷🇺 <a href="README.ru.md">Русский</a> • 🇬🇧 <b>English</b>
</div>

<div align="center">

# lexn — Lexicon Neo

**Classic Lexicon / FAR UX in a modern Rust TUI** — Lotus menus, F-bar layers, dual keymap, multi-window buffers, pocket clipboard, blocks, themes, and tree-sitter highlighting.

[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Crates.io](https://img.shields.io/crates/v/lexn)](https://crates.io/crates/lexn)
[![Release](https://img.shields.io/github/v/release/max-ramas/lexicon-neo?color=blue)](https://github.com/max-ramas/lexicon-neo/releases)
![Downloads](https://img.shields.io/github/downloads/max-ramas/lexicon-neo/total)
![CI](https://github.com/max-ramas/lexicon-neo/actions/workflows/ci.yml/badge.svg)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows*-lightgrey)](#install)

[Why](#why) • [Compare](#compare) • [Features](#features) • [Quick start](#quick-start) • [Keys](#keys) • [Install](#install) • [Docs](#docs) • [License](#license)

\*Windows is best-effort (TTY reclaim / PowerShell clipboard).

</div>

---

> ### Privacy
> **lexn** is local-first. It does not collect telemetry, open analytics connections, or upload your files.
> The only optional network contact with RMS is an **update check** against [`update.rms-ds.com`](https://update.rms-ds.com)
> (OS, CPU architecture, and version — no account, no file contents). Turn it off with `LEXN_NO_UPDATE_CHECK=1`
> when that client path ships. Installers and `cargo binstall` may also fetch release assets you request.

---

## Why

Lexicon and FAR taught a generation of editors how a dense TUI can still feel fast: Lotus menus, layered F-keys, dual panels, a pocket clipboard, linear and rectangular blocks. **lexn** keeps that muscle memory and ships a Rust stack — rope buffer, atomic saves, themes, git gutter, project fuzzy find, Markdown view, and a modern/classic keymap switch — without turning into a DOS word processor.

**Status:** early beta / dogfood (`0.1.0`). See [docs/release.md](docs/release.md) before trusting sole copies of important files.

## Compare

Where **lexn** sits next to common terminal editors (built-in only — plugins marked ⚠️):

| Feature | nano | micro | vim | **lexn** |
| --- | --- | --- | --- | --- |
| Learning curve | Low (cryptic chords) | Zero (GUI-like) | High (modes) | **Zero** (Lotus menu + F-keys) |
| Mouse | ❌ | ✅ | ⚠️ config | ✅ (menus, FM, dialogs, select) |
| Dual-pane file manager | ❌ | ❌ | ❌ | ✅ FAR-style |
| File ops (cp / mv / rm / mkdir) | ❌ | ❌ | ⚠️ shell | ✅ F5–F8 |
| Attributes (chmod) | ❌ | ❌ | ❌ | ✅ Ctrl+A |
| Quick Look + folder size (Space) | ❌ | ❌ | ❌ | ✅ |
| Multi-document (≤10 windows) | ❌ | ⚠️ tabs | ⚠️ buffers | ✅ Alt+1…9 / Window menu |
| Native chords (Ctrl+C/V/Z/S) | ❌ | ✅ | ⚠️ remap | ✅ (+ Select all) |
| Dual keymap (modern / classic) | ❌ | ❌ | ❌ | ✅ live switch |
| Soft wrap | ⚠️ | ✅ | ⚠️ | ✅ paragraph gutter |
| Syntax highlighting | ⚠️ basic regex | ✅ | ✅ | ✅ tree-sitter |
| Git gutter + Diff vs HEAD | ❌ | ⚠️ plugin | ⚠️ plugin | ✅ built-in |
| Embedded subshell (Ctrl+O) | ❌ | ❌ | ⚠️ `:terminal` | ✅ FAR/MC toggle |
| Rectangular blocks | ❌ | ❌ | ✅ modal | ✅ modeless |
| Multi-cursor | ❌ | ❌ | ⚠️ plugin | ✅ grouped undo |
| Pocket clipboard | ❌ | ❌ | ⚠️ registers | ✅ |
| OSC 52 (SSH clipboard) | ❌ | ❌ | ⚠️ plugin | ✅ (+ OS clipboard) |
| Box-draw / table join | ❌ | ❌ | ❌ | ✅ auto-join |
| Markdown view | ❌ | ❌ | ⚠️ plugin | ✅ |
| Project grep / replace | ❌ | ❌ | ⚠️ plugin | ✅ |
| `[[wikilink]]` / wiki panel | ❌ | ❌ | ⚠️ plugin | ✅ |
| Session restore | ❌ | ⚠️ | ⚠️ | ✅ buffers, views, theme |
| `.lex` (CP866 / UTF-8) | ❌ | ❌ | ❌ | ✅ |
| Themes | ❌ | ✅ | ✅ | ✅ 7 built-ins + editor |
| Deploy deps | system libs | one binary | runtime files | **0** (static binary) |
| Binary size (approx.) | ~100 KiB | ~10 MiB | ~3 MiB | ~16.5 MiB |

## Features

| Area | What you get |
| --- | --- |
| **Chrome** | Lotus menu bar, F1–F10 strip (Alt / Shift / Ctrl+K layers), dual FAR-style file manager panels |
| **Editing** | Rope document, undo/redo (grouped multi-cursor), linear/rect blocks, pocket + OSC 52 / OS clipboard |
| **Keymaps** | `modern` and `classic` Lexicon profiles → one Action registry ([docs/keymap.md](docs/keymap.md)) |
| **Views** | Soft wrap (paragraph gutter), Markdown render, hex view, git diff vs HEAD |
| **Project** | Tree + fuzzy explorer, Quick Look, project grep/replace, `[[wikilink]]` / wiki panel |
| **Markup** | Bold / italic / underline / code (Alt+F1–F4; Ctrl/Cmd+B/I/U/\` in Markdown); paragraph align + reflow |
| **Themes** | Built-ins + JSON theme editor; UI language picker (en / ru) |
| **Sessions** | Restore buffers, cursors, scroll, theme, lang, per-file view flags |
| **Formats** | UTF-8; `.lex` with CP866/UTF-8 detect; `lexn --to-md` |

## Quick start

```bash
cargo run -p lexn                          # empty TUI — never dumps --help
cargo run -p lexn -- README.md
cargo run -p lexn -- --theme helix-dark --lang ru src/main.rs
printf 'hello\n' | cargo run -p lexn       # pipe → untitled buffer
cargo run -p lexn -- --list-themes         # batch (no UI)
cargo run -p lexn -- --to-md old.lex       # .lex → Markdown (stdout)
cargo run -p lexn -- --help                # help only when asked (-h / -?)
```

**Golden rule:** no args on a TTY → interactive editor (DOS `lex` / `nc` style). Flags are for scripts and `--help`. Details: [docs/cli-ux.md](docs/cli-ux.md).

Bare `lexn` opens the **file manager** first. Space = Quick Look; Enter on large/image/binary asks confirm (Y/N · ←/→; ↑/↓ keep browsing).

## Keys

Modern and classic chords share one Action registry — full map in [docs/keymap.md](docs/keymap.md). Help (F1) lists the live set.

| Key | Action |
|-----|--------|
| F10 / Esc | Lotus menu (click titles / items; wheel scrolls the open menu; Window lists buffers) |
| F1 | Help (scrollable); Help → About for version / RMS |
| F2 / Ctrl+E | File manager (tree; type to fuzzy) |
| Ctrl+O | Toggle shell (MC/FAR; Ctrl+O again / `exit` / Ctrl+D to return) |
| Insert / Ctrl+T · F5–F8 | FM: mark · copy · ren/mov · mkdir · delete (Ctrl+A = chmod) |
| Space · Ctrl+F3 · ↑↓ in QL | FM: Quick Look (dir size) · cycle sort · preview scroll (⌥/⌃↑↓ page) |
| F3 | Save as… *(classic: select)* |
| F4 / Ctrl+F | Find · F5 / Ctrl+H Replace |
| F7 / F8 | Pocket copy / paste *(classic F8 = center)* |
| Alt+1…9 / Alt+0 | Switch / list windows |
| Alt+Z · View → Soft wrap | Soft wrap; gutter = paragraph numbers |
| Alt+F1…F4 | Bold / italic / underline / code |
| Ctrl/Cmd+B I U \` | Markup in Markdown (Tab ≠ italic at BOL) |
| Ctrl+K, then letter | Prefix (S save, Q quit, M MD view, D diff, H hex, R/P macro, Y theme edit, L keymap…) |
| Ctrl+G / Ctrl+T / Ctrl+L | Gutter · theme picker · UI language |
| Ctrl+A · Ctrl/Cmd+C X V | Select all (+ copy). macOS Terminal steals ⌘A for screen select |
| Ctrl+S / Ctrl+Z / Ctrl+Y / Ctrl+Q | Save · undo · redo · quit (dirty confirm) |
| Mouse | Menu, F-bar, pick-list dialogs, editor select, FM divider, wheel in Help / QL / MD / editor |

## Architecture

```
ThemeDefault → Syntax → DocumentMarkup (.lex) → Selection
```

| Crate | Role |
| --- | --- |
| `lexn-core` | Rope, markup, pocket, undo, box-join, wikilinks/tags |
| `lexn-tui` | Lexicon chrome, FM, grep, wiki, dialogs, soft wrap, mouse |
| `lexn-highlight` | `Highlighter` + themes + tree-sitter (optional syntect) |
| `lexn-io` | UTF-8, `.lex` (0xFF), `--to-md`, atomic save |
| `lexn-i18n` | Multilingual UI strings |

Vision: [docs/vision.md](docs/vision.md) · deeper notes: [docs/architecture.md](docs/architecture.md).

## Themes

Built-in: `lexicon-blue`, `helix-dark`, `solarized-dark`, `solarized-light`, `gruvbox-dark`, `catppuccin-mocha`, `nord`.

```bash
lexn --theme gruvbox-dark
lexn --theme ./themes/lexicon-blue.json
```

Custom themes: View → Theme editor (`Ctrl+K Y`) → `~/.config/lexn/themes/`.

## Install

```bash
# Homebrew (shared RMS tap) — recommended
brew tap max-ramas/tap
brew install lexn

# Prebuilt binary from GitHub Releases
cargo binstall --git https://github.com/max-ramas/lexicon-neo lexn
# or: download lexn_*_*.tar.gz / .zip from the Releases page

# From git / a clone (binary is still named `lexn`)
cargo install --git https://github.com/max-ramas/lexicon-neo --locked
# cargo install --path crates/lexn --force

lexn --version
```

> **Note:** the crates.io name `lexn` is already taken by an unrelated project, and several `lexn-*` placeholder crates block a clean workspace publish. Prefer Homebrew / GitHub Releases / `cargo install --git` until package names are remapped (tracked for a follow-up).

Release CI (tag `v*`) builds linux (x86_64 + aarch64) / macOS arm64 / Windows, attaches assets to the GitHub Release, signs `release.json` for the RMS update center when secrets are present, and notifies the Homebrew tap. See [docs/release.md](docs/release.md) and [docs/homebrew.md](docs/homebrew.md).

## Docs

| Doc | Topic |
| --- | --- |
| [CHANGELOG.md](CHANGELOG.md) | What shipped |
| [docs/keymap.md](docs/keymap.md) | Action registry & profiles |
| [docs/cli-ux.md](docs/cli-ux.md) | TTY vs flags |
| [docs/release.md](docs/release.md) | 0.1.0 readiness & pipeline |
| [docs/homebrew.md](docs/homebrew.md) | Tap / bottle notes |
| [docs/vision.md](docs/vision.md) | Product focus |

## License

[AGPL-3.0-only](LICENSE) — GNU Affero General Public License v3.0.

RMS Digital Services · [rms-ds.com](https://rms-ds.com) · [support@rms-ds.com](mailto:support@rms-ds.com)
