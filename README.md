<div align="center">
🇷🇺 <a href="README.ru.md">Русский</a> • 🇬🇧 <b>English</b>
</div>

<div align="center">

# lexn — Lexicon Neo

**A desktop-style text editor and file manager for your terminal.**  
Familiar menus, mouse support, standard shortcuts, Markdown preview, and instant shell access — in a single ~17 MB binary.

[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Crates.io](https://img.shields.io/crates/v/lexicon-neo)](https://crates.io/crates/lexicon-neo)
[![Release](https://img.shields.io/github/v/release/max-ramas/lexicon-neo?color=blue)](https://github.com/max-ramas/lexicon-neo/releases)
![Downloads](https://img.shields.io/github/downloads/max-ramas/lexicon-neo/total)
![CI](https://github.com/max-ramas/lexicon-neo/actions/workflows/ci.yml/badge.svg)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows*-lightgrey)](#install)

[Why](#why) • [Compare](#compare) • [Features](#features) • [Quick start](#quick-start) • [Keys](#keys) • [Install](#install) • [Docs](#docs) • [License](#license)

\*Windows is best-effort (TTY reclaim / PowerShell clipboard).

</div>

---

> ### Privacy
>
> **lexn** is local-first. The editor itself never opens a network connection: no telemetry, no analytics, no file uploads. Installers and `cargo binstall` only fetch release assets when you ask them to.
>
> The one exception is explicit: `lexn --check-update` asks [`update.rms-ds.com`](https://update.rms-ds.com) whether a newer release exists. The request carries the channel, OS, CPU architecture and your version (no account, no file names or contents); like any web request it exposes your IP address to the server. Nothing is downloaded or installed. Set `LEXN_NO_UPDATE_CHECK=1` to disable it.

---

## Screenshots

<p align="center">
  <img src="docs/media/lexn-demo.gif" alt="lexn demo" width="900">
</p>

| | |
| --- | --- |
| ![Editor with syntax highlighting and git markers](docs/media/editor.png)<br><sub>Editor with syntax highlighting and git markers</sub> | ![Markdown preview](docs/media/markdown.png)<br><sub>Markdown preview</sub> |
| ![File manager with Quick Look](docs/media/files.png)<br><sub>File manager with Quick Look</sub> | ![Theme picker](docs/media/themes.png)<br><sub>Theme picker</sub> |
| ![Lotus menu](docs/media/menu.png)<br><sub>Lotus menu</sub> |  |

## Why

You get a TUI that behaves like a small desktop suite: Lotus menus, F-key layers, dual-pane file manager, multi-window buffers, pocket clipboard, Markdown view, themes, and a modern/classic keymap — without leaving the terminal.

The UX lineage is **Lexicon** and **FAR**: dense, fast, menu-driven. **lexn** keeps that muscle memory on a modern Rust stack (rope buffer, atomic saves, tree-sitter, git gutter) without becoming a DOS word processor.

**Status:** early beta / dogfood (`0.2.0`). See [docs/release.md](docs/release.md) before trusting sole copies of important files.

## Compare

Legend: **✅** on by default / ready to use · **⚠️ built-in** available without plugins but needs enablement or is a different UX · **⚠️ plugin** needs a plugin · **❌** not available.

| Feature | nano | micro | vim | **lexn** |
| --- | --- | --- | --- | --- |
| Learning curve | Low (cryptic chords) | Zero (GUI-like) | High (modes) | **Zero** (menus + F-keys) |
| Mouse | ⚠️ built-in (often off by default) | ✅ | ⚠️ built-in (`set mouse=a`) | ✅ on by default (menus, FM, dialogs, select) |
| Dual-pane file manager | ❌ | ❌ | ❌ | ✅ FAR-style |
| File ops (cp / mv / rm / mkdir) | ❌ | ❌ | ⚠️ shell / netrw | ✅ F5–F8 |
| Attributes (chmod) | ❌ | ❌ | ❌ | ✅ Ctrl+A |
| Quick Look + folder size (Space) | ❌ | ❌ | ❌ | ✅ |
| Multi-document | ⚠️ built-in buffers (not windows) | ✅ tabs | ✅ buffers + tabs | ✅ ≤10 windows (Alt+1…9) |
| Native chords (Ctrl+C/V/Z/S) | ❌ | ✅ | ⚠️ remap / modes | ✅ (+ Select all) |
| Dual keymap (modern / classic) | ❌ | ❌ | ❌ | ✅ live switch |
| Soft wrap | ⚠️ | ✅ | ⚠️ built-in | ✅ paragraph gutter |
| Syntax highlighting | ⚠️ basic | ✅ | ✅ | ✅ tree-sitter |
| Git gutter + Diff vs HEAD | ❌ | ⚠️ plugin | ⚠️ plugin | ✅ built-in |
| Embedded subshell | ❌ | ❌ | ✅ `:terminal` | ✅ Ctrl+O FAR/MC toggle |
| Rectangular blocks | ❌ | ❌ | ✅ visual-block (modal) | ✅ modeless |
| Multi-cursor | ❌ | ❌ | ⚠️ plugin | ✅ grouped undo |
| Secondary clipboard | ❌ | ❌ | ✅ registers | ✅ pocket |
| OSC 52 (SSH clipboard) | ❌ | ❌ | ⚠️ plugin / term | ✅ (+ OS clipboard) |
| Box-draw / table join | ❌ | ❌ | ❌ | ✅ auto-join |
| Markdown preview | ❌ | ❌ | ⚠️ plugin | ✅ |
| Project search / replace | ❌ | ❌ | ✅ `:grep` / `:vimgrep` (+ replace) | ✅ project UI |
| `[[wikilink]]` / wiki panel | ❌ | ❌ | ⚠️ plugin | ✅ |
| Session restore | ❌ | ⚠️ | ✅ `:mksession` | ✅ buffers, views, theme |
| `.lex` (CP866 / UTF-8) | ❌ | ❌ | ❌ | ✅ |
| Themes | ❌ | ✅ | ✅ | ✅ 7 built-ins + editor |
| Deploy | system package | one binary | often + runtime files | **one binary**, no separate runtime to install |
| Binary size (approx.) | ~100 KiB | ~10 MiB | ~3 MiB | ~17 MiB |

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
cargo run -p lexicon-neo                          # empty TUI — never dumps --help
cargo run -p lexicon-neo -- README.md
cargo run -p lexicon-neo -- --theme helix-dark --lang ru src/main.rs
printf 'hello\n' | cargo run -p lexicon-neo       # pipe → untitled buffer
cargo run -p lexicon-neo -- --list-themes         # batch (no UI)
cargo run -p lexicon-neo -- --check-update        # newer release? (signed answer)
cargo run -p lexicon-neo -- --to-md old.lex       # .lex → Markdown (stdout)
cargo run -p lexicon-neo -- --help                # help only when asked (-h / -?)
```

**Golden rule:** no args on a TTY → interactive editor (DOS `lex` / `nc` style). Flags are for scripts and `--help`. Details: [docs/cli-ux.md](docs/cli-ux.md).

Bare `lexn` opens the **file manager** first. Space = Quick Look; Enter on large/image/binary asks confirm (Y/N · ←/→; ↑/↓ keep browsing).

## Keys

Modern and classic chords share one Action registry — full map in [docs/keymap.md](docs/keymap.md). Help (F1) lists the live set.

| Key | Action |
|-----|--------|
| F10 / Esc | Lotus menu (click titles / items; wheel scrolls the open menu; Window lists buffers) |
| F1 | Help (scrollable); Help → About for version / RMS |
| F2 / Ctrl+E (in Markdown, Ctrl+E formats code) | File manager (tree; type to fuzzy) |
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
| `lexicon-neo` | **Only crates.io package** — installs the `lexn` binary |
| `lexn-core` | Rope, markup, pocket, undo (workspace, not published) |
| `lexn-tui` | Lexicon chrome, FM, dialogs (workspace, not published) |
| `lexn-highlight` | Themes + tree-sitter (workspace, not published) |
| `lexn-io` | UTF-8 / `.lex` codecs (workspace, not published) |
| `lexn-i18n` | UI catalogs (workspace, not published) |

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
# crates.io (package lexicon-neo → installs the `lexn` binary)
cargo install lexicon-neo --locked

# Prebuilt binary (GitHub Releases)
cargo binstall lexicon-neo

# Homebrew (shared RMS tap)
brew tap max-ramas/tap
brew install lexn

# From a clone
cargo install --path crates/lexn --force

lexn --version
```

**Alpine / Docker:** `lexnm`, the same editor as a small static musl binary — see [docs/mini.md](docs/mini.md).

Release CI (tag `v*`) builds linux (x86_64 + aarch64) / macOS arm64 / Windows — portable `.tar.gz`/`.zip` **and** native `.deb`/`.rpm`/`.pkg`/`.msi` (Memory-style) — attaches them to the GitHub Release, signs the `lexn` and `lexnm` release manifests for the RMS update center when secrets are present, publishes crates.io, and notifies the Homebrew tap. See [docs/release.md](docs/release.md) and [docs/homebrew.md](docs/homebrew.md).

### Upgrading, rollback and signatures

`lexn --check-update` says whether a newer release exists; upgrade with the tool you installed with. To go back, install the previous version (`cargo install lexicon-neo --version X.Y.Z --locked`, or the older asset from [Releases](https://github.com/max-ramas/lexicon-neo/releases)). The macOS binary and `.pkg` are signed with a Developer ID and notarized by Apple. Windows files are **not code-signed**, so the system will warn about them.

## Your data

- **`.lex` encodings:** detected on open (CP866 / UTF-8), chosen on Save as, changed with `Ctrl+K N`, forced with `--encoding cp866|cp1251|utf8`. Text that does not fit the encoding is never silently replaced.
- **Questions before loss:** a file changed outside lexn, an existing Save as target, copy/move over existing files and project-wide replace all ask first.
- **Recovery:** unsaved buffers are copied to `~/.config/lexn/recovery/` and offered back after a crash or a closed terminal.
- **Sessions** live in `~/.config/lexn/sessions/`; nothing is written into your projects.

## Docs

| Doc | Topic |
| --- | --- |
| [CHANGELOG.md](CHANGELOG.md) | What shipped |
| [docs/keymap.md](docs/keymap.md) | Action registry & profiles |
| [docs/cli-ux.md](docs/cli-ux.md) | TTY vs flags |
| [docs/release.md](docs/release.md) | Release readiness & pipeline |
| [docs/homebrew.md](docs/homebrew.md) | Tap / bottle notes |
| [docs/mini.md](docs/mini.md) | `lexnm`, the small build for Alpine / Docker |
| [docs/vision.md](docs/vision.md) | Product focus |

## License

[AGPL-3.0-only](LICENSE) — GNU Affero General Public License v3.0.

RMS Digital Services · [rms-ds.com](https://rms-ds.com) · [support@rms-ds.com](mailto:support@rms-ds.com)
