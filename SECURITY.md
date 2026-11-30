# Security policy

Please report vulnerabilities privately to [max@rms-ds.com](mailto:max@rms-ds.com), not in a public issue.
Include the version (`lexn -V`), the operating system and steps to reproduce.

Fixes ship in the newest release only (the project is in early beta).

## What to expect from lexn

- The editor opens no network connections; `lexn --check-update` is the only exception.
- Release manifests are signed (minisign); the trusted keys are listed in `crates/lexn/src/update.rs`.
- macOS and Windows installers are not code-signed yet.
- Unsaved buffers are copied to `~/.config/lexn/recovery/` (owner-only) until saved or discarded.
- Ctrl+O starts your shell; text copied to the clipboard may also be sent to the terminal (OSC 52).
