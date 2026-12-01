<div align="center">
🇷🇺 <a href="README.ru.md">Русский</a> • 🇬🇧 <b>English</b>
</div>

<div align="center">

# lexn — Lexicon Neo

**A desktop-style text editor and file manager for your terminal.**  
Familiar menus, mouse support, standard shortcuts, Markdown preview, and instant shell access — in a single binary: `lexn` (~19 MB), or [`lexnm`](#lexnm-for-alpine-and-docker) (~2 MB) for Alpine and Docker.

[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Crates.io](https://img.shields.io/crates/v/lexicon-neo)](https://crates.io/crates/lexicon-neo)
[![Release](https://img.shields.io/github/v/release/max-ramas/lexicon-neo?color=blue)](https://github.com/max-ramas/lexicon-neo/releases)
![Downloads](https://img.shields.io/github/downloads/max-ramas/lexicon-neo/total)
![CI](https://github.com/max-ramas/lexicon-neo/actions/workflows/ci.yml/badge.svg)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows*-lightgrey)](#install)

[Why](#why) • [lexnm](#lexnm-for-alpine-and-docker) • [Download](#download) • [Compare](#compare) • [Features](#features) • [Quick start](#quick-start) • [Keys](#keys) • [Install](#install) • [Docs](#docs) • [License](#license)

\*Windows is best-effort (TTY reclaim / PowerShell clipboard).

</div>

---

> ### Privacy
>
> **lexn** is local-first. The editor itself never opens a network connection: no telemetry, no analytics, no file uploads. Installers and `cargo binstall` only fetch release assets when you ask them to.
>
> The one exception is explicit: `lexn --check-update` asks [`update.rms-ds.com`](https://update.rms-ds.com) whether a newer release exists. The request carries the channel, OS, CPU architecture and your version (no account, no file names or contents); like any web request it exposes your IP address to the server. Nothing is downloaded or installed. `lexnm --check-update` does the same through the system `curl` or `wget`. Set `LEXN_NO_UPDATE_CHECK=1` to disable it.
>
> The [download links](#download) point to the same server, which counts downloads (the links are marked `src=readme`).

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

**Status:** early beta / dogfood (`0.3.0`). See [docs/release.md](docs/release.md) before trusting sole copies of important files.

## lexnm for Alpine and Docker

Development and DevOps work also has places where a light binary matters more than rich highlighting. `lexnm` (Lexicon Neo Mini) is made for Alpine and Docker images: the convenience and power of Lexicon Neo in one static binary of about 2 MB, with the size saved on parts that are not critical. Syntax highlighting is simplified — whoever has got as far as building Alpine and Docker images will cope with that easily :)

Everything on this page applies to both, except what the [comparison table](#compare) and [docs/mini.md](docs/mini.md) list: highlighting, size, platforms and the way `--check-update` connects.

## Download

The links always serve the latest release from [update.rms-ds.com](https://update.rms-ds.com).

| System | `lexn` | `lexnm` |
| --- | --- | --- |
| Linux x86_64 | [.deb](https://update.rms-ds.com/get/lexn/deb?platform=linux&arch=amd64&src=readme) · [.rpm](https://update.rms-ds.com/get/lexn/rpm?platform=linux&arch=amd64&src=readme) · [.tar.gz](https://update.rms-ds.com/get/lexn/tar.gz?platform=linux&arch=amd64&src=readme) | [.tar.gz](https://update.rms-ds.com/get/lexnm/tar.gz?platform=linux&arch=amd64&src=readme) |
| Linux aarch64 | [.deb](https://update.rms-ds.com/get/lexn/deb?platform=linux&arch=arm64&src=readme) · [.rpm](https://update.rms-ds.com/get/lexn/rpm?platform=linux&arch=arm64&src=readme) · [.tar.gz](https://update.rms-ds.com/get/lexn/tar.gz?platform=linux&arch=arm64&src=readme) | [.tar.gz](https://update.rms-ds.com/get/lexnm/tar.gz?platform=linux&arch=arm64&src=readme) |
| macOS (Apple Silicon) | [.pkg](https://update.rms-ds.com/get/lexn/pkg?platform=darwin&arch=arm64&src=readme) · [.tar.gz](https://update.rms-ds.com/get/lexn/tar.gz?platform=darwin&arch=arm64&src=readme) | — |
| Windows x64 | [.msi](https://update.rms-ds.com/get/lexn/msi?platform=windows&arch=amd64&src=readme) · [.zip](https://update.rms-ds.com/get/lexn/zip?platform=windows&arch=amd64&src=readme) | — |

`lexnm` in an image (BuildKit picks the architecture):

```dockerfile
FROM alpine:3.22
ARG TARGETARCH
RUN wget -qO- "https://update.rms-ds.com/get/lexnm/tar.gz?platform=linux&arch=${TARGETARCH}&src=readme" \
    | tar -xz -C /usr/local/bin lexnm
```

## Compare

Legend: **✅** on by default / ready to use · **⚠️ built-in** available without plugins but needs enablement or is a different UX · **⚠️ plugin** needs a plugin · **❌** not available.

| Feature | **lexn** | **lexnm** | nano | micro | vim |
| --- | --- | --- | --- | --- | --- |
| Learning curve | **Zero** (menus + F-keys) | **Zero** (menus + F-keys) | Low (cryptic chords) | Zero (GUI-like) | High (modes) |
| Mouse | ✅ on by default (menus, FM, dialogs, select) | ✅ on by default (menus, FM, dialogs, select) | ⚠️ built-in (often off by default) | ✅ | ⚠️ built-in (`set mouse=a`) |
| Dual-pane file manager | ✅ FAR-style | ✅ FAR-style | ❌ | ❌ | ❌ |
| File ops (cp / mv / rm / mkdir) | ✅ F5–F8 | ✅ F5–F8 | ❌ | ❌ | ⚠️ shell / netrw |
| Attributes (chmod) | ✅ Ctrl+A | ✅ Ctrl+A | ❌ | ❌ | ❌ |
| Quick Look + folder size (Space) | ✅ | ✅ | ❌ | ❌ | ❌ |
| Multi-document | ✅ ≤10 windows (Alt+1…9) | ✅ ≤10 windows (Alt+1…9) | ⚠️ built-in buffers (not windows) | ✅ tabs | ✅ buffers + tabs |
| Native chords (Ctrl+C/V/Z/S) | ✅ (+ Select all) | ✅ (+ Select all) | ❌ | ✅ | ⚠️ remap / modes |
| Dual keymap (modern / classic) | ✅ live switch | ✅ live switch | ❌ | ❌ | ❌ |
| Soft wrap | ✅ paragraph gutter | ✅ paragraph gutter | ⚠️ | ✅ | ⚠️ built-in |
| Syntax highlighting | ✅ tree-sitter | ✅ lightweight (comments, strings, keywords) | ⚠️ basic | ✅ | ✅ |
| Git gutter + Diff vs HEAD | ✅ built-in | ✅ built-in | ❌ | ⚠️ plugin | ⚠️ plugin |
| Embedded subshell | ✅ Ctrl+O FAR/MC toggle | ✅ Ctrl+O FAR/MC toggle | ❌ | ❌ | ✅ `:terminal` |
| Rectangular blocks | ✅ modeless | ✅ modeless | ❌ | ❌ | ✅ visual-block (modal) |
| Multi-cursor | ✅ grouped undo | ✅ grouped undo | ❌ | ❌ | ⚠️ plugin |
| Secondary clipboard | ✅ pocket | ✅ pocket | ❌ | ❌ | ✅ registers |
| OSC 52 (SSH clipboard) | ✅ (+ OS clipboard) | ✅ (+ OS clipboard) | ❌ | ❌ | ⚠️ plugin / term |
| Box-draw / table join | ✅ auto-join | ✅ auto-join | ❌ | ❌ | ❌ |
| Markdown preview | ✅ | ✅ | ❌ | ❌ | ⚠️ plugin |
| Project search / replace | ✅ project UI | ✅ project UI | ❌ | ❌ | ✅ `:grep` / `:vimgrep` (+ replace) |
| `[[wikilink]]` / wiki panel | ✅ | ✅ | ❌ | ❌ | ⚠️ plugin |
| Session restore | ✅ buffers, views, theme | ✅ buffers, views, theme | ❌ | ⚠️ | ✅ `:mksession` |
| `.lex` (CP866 / UTF-8) | ✅ | ✅ | ❌ | ❌ | ❌ |
| Themes | ✅ 7 built-ins + editor | ✅ 7 built-ins + editor | ❌ | ✅ | ✅ |
| Deploy | **one binary**, no separate runtime to install | **one static binary** for Alpine / Docker (Linux x86_64 / aarch64) | system package | one binary | often + runtime files |
| Binary size (approx.) | ~18–19 MiB | **~1.7–2 MiB** | ~100 KiB | ~10 MiB | ~3 MiB |

## Features

The same in `lexn` and `lexnm`; only syntax highlighting is simpler in `lexnm`.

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
| `lexn-highlight` | Themes + tree-sitter, lightweight scanner for `lexnm` (workspace, not published) |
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
brew install max-ramas/tap/lexn

# From a clone
cargo install --path crates/lexn --force

lexn --version
```

`lexnm` has [ready-made archives](#download); to build it from crates.io instead (on ARM use `aarch64-unknown-linux-musl`):

```bash
rustup target add x86_64-unknown-linux-musl
cargo install lexicon-neo --locked --target x86_64-unknown-linux-musl \
  --profile mini --no-default-features --features mini --bin lexnm
lexnm --version
```

Ready-made files, including `lexnm` for Alpine / Docker: [Download](#download).

Release CI (tag `v*`) builds linux (x86_64 + aarch64) / macOS arm64 / Windows — portable `.tar.gz`/`.zip` **and** native `.deb`/`.rpm`/`.pkg`/`.msi` (Memory-style), plus the static `lexnm` archives for Linux — attaches them to the GitHub Release, signs the `lexn` and `lexnm` release manifests for the RMS update center when secrets are present, publishes crates.io, and notifies the Homebrew tap. See [docs/release.md](docs/release.md) and [docs/homebrew.md](docs/homebrew.md).

### Upgrading, rollback and signatures

`lexn --check-update` says whether a newer release exists; upgrade with the tool you installed with. To go back, install the previous version (`cargo install lexicon-neo --version X.Y.Z --locked`, or the older asset from [Releases](https://github.com/max-ramas/lexicon-neo/releases)). `lexnm --check-update` works the same way: download the newer archive or rebuild the image; an older version is on the same Releases page. The macOS binary and `.pkg` are signed with a Developer ID and notarized by Apple. Windows files are **not code-signed**, so the system will warn about them. The release manifests of both products are signed, and `--check-update` verifies that signature.

## Your data

`lexn` and `lexnm` treat files the same way and share `~/.config/lexn/`.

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
