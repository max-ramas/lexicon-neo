# CLI UX — golden rule

`lexn` follows the MS-DOS axiom: **launch into a living screen**, not a help wall.

| Invocation | Behavior |
|------------|----------|
| `lexn` on an interactive TTY | Restore the saved session; otherwise TUI + **file manager** over an empty untitled buffer |
| *(in FM)* Space | Quick Look preview (PgUp/PgDn / Alt+↑↓ scroll) |
| *(in FM)* Enter on ≥1 MiB / image / binary | Confirm Y/N · ←/→ · ↑/↓ keep browsing |
| `lexn file.md a.rs …` | TUI with those files (max 10, the rest are reported); a missing path is a new file |
| `cmd \| lexn` | Read stdin into an untitled buffer, reclaim `/dev/tty`, open TUI |
| `lexn -h` / `--help` / `-?` | Print flag help — **only** when asked (quote `'-?'` in zsh) |
| `lexn -V` / `--version` | Brand block: product, developer, site, version |
| `lexn --check-update` | Batch: is there a newer signed release? |
| `lexn --encoding cp1251 old.lex` | Open (or convert with `--to-md`) in a given `.lex` encoding |
| `lexn --list-themes` | Batch: list themes, no TUI |
| `lexn --to-md old.lex` | Convert to Markdown on stdout, no TUI |

Automation and scripts use explicit flags. Humans get the editor immediately.

## Pipe + TTY reclaim

After consuming a redirected stdin, Unix builds reopen the controlling terminal on fd 0 (`/dev/tty`) so crossterm can read keys. Windows relies on the Console API (best-effort).
