# Architecture

The workspace has six crates; publishing flattens them into the single `lexicon-neo` package. Product scope: [vision.md](vision.md). Build variants: [mini.md](mini.md).

## Highlighter

```text
set_text(full document) → rebuild full-document state
on_edit(TextEdit) → update parser state
highlights(visible_byte_range) → Vec<HighlightSpan>
```

Default: tree-sitter. Optional: syntect. Mini uses the lightweight scanner. Grouped undo/redo forces a full text resync rather than submitting only the last child edit. Syntax spans are ephemeral; document markup is stored separately.

## Pocket / clipboard

The pocket copies document text and optional markup, never gutter pixels or syntax spans. OSC 52 sets the terminal clipboard only; native clipboard reads/writes invoke platform helpers. The internal pocket works without external tools.

## Files and UI state

Ordinary saves use a synced sibling temporary file followed by rename. Symlinks are followed; hard-linked files are written in place to retain their links. Permissions are retained, but ACLs and extended attributes are not. Overwrite questions, project replacement and recovery are coordinated in `app_files.rs`.

Sessions are keyed by project path under `~/.config/lexn/sessions/`, with a global `session.json` fallback. Recovery snapshots dirty buffers every 2 seconds; startup offers snapshots whose heartbeat is at least 30 seconds old. Neither session nor recovery storage is a substitute for backups.

The file manager has one directory tree and a second information/preview pane. Ctrl+O restores the real terminal and runs a child shell; it does not maintain a persistent embedded terminal session. See [keymap.md](keymap.md).

## Build metadata

`Cargo.toml` owns the version and minimum Rust version. `scripts/flatten-for-crates-io.py` reads both values when generating the crates.io manifest. CI checks the workspace and flattened package on Rust 1.90.0, in full and Mini configurations.
