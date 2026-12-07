# Release readiness (0.4.2)

## Current release: 0.4.2

This release includes safe project replacement, grouped multicursor undo/redo, crash recovery and save protections. Validation, build targets and known limitations are listed below; save semantics and recovery timing are described in [README → Your data](../README.md#your-data).

### Green
- [x] `cargo test --workspace` / `clippy -D warnings`
- [x] Save through synced temp → rename for ordinary files; hard-linked files are rewritten in place to preserve links (not atomic); ACLs and extended attributes are not carried over
- [x] Project replace updates open buffers in-memory (no dirty clobber via reload)
- [x] Multicursor delete/backspace undo/redo order + group HL resync
- [x] Release profile: LTO + strip
- [x] CLI golden rule (TTY → TUI; help only on `-h`)
- [x] Dirty quit confirm; `.lex` encoding auto-detect
- [x] AGPL-3.0-only `LICENSE` + Cargo metadata
- [x] README (EN) + README.ru.md + keymap + changelog
- [x] Release CI: multi-arch binaries → GitHub Releases
- [x] Update-center release manifests (when signing secrets present)
- [x] crates.io publish + Homebrew tap dispatch

### Gaps / known limits
- Source builds with the current lockfile require Rust 1.90+; workspace and flattened crates.io metadata must stay aligned.
- Linux full builds use GNU/glibc on Ubuntu 24.04; the CI symbol-version ceiling is glibc 2.39, not proof of compatibility with older distributions. Mini uses static musl for Alpine.
- Git integration needs `git`; native Linux clipboard needs external helpers. OSC 52 is copy-only; SSH paste uses the terminal.
- FM has one directory tree plus an info/preview pane, not two directory panels. Shell visits start a new child process; Ctrl+O returns by exiting it in bash/zsh/fish.
- Recovery writes every 2s and offers snapshots at startup only after 30s without a heartbeat. Immediate restarts may not offer recovery.
- Project search/replace filters file extensions/names and UTF-8 content, skips symlinks/hidden directories and files over 512 KiB; `.env` is excluded. Search displays up to 200 matching lines; replacement scans independently.
- `app.rs` still a large orchestrator (markup/format extracted; more splits TBD)
- Scenario coverage (emoji, rect blocks, session restore) still thin vs unit count
- Windows: best-effort TTY reclaim; clipboard via PowerShell `Get-Clipboard` / `Set-Clipboard`
- `lexn --check-update` reports a newer signed release; self-update and rollback are not implemented (upgrade via brew / cargo / GH assets)
- Incremental highlight uses Query captures (no injections / locals like full tree-sitter-highlight)

### Release CI

Tag `v*` → `.github/workflows/release.yml`:

| Asset | Target |
| --- | --- |
| `lexn_<ver>_x86_64-unknown-linux-gnu.tar.gz` | Linux x86_64 portable |
| `lexn_<ver>-1_amd64.deb` / `lexn_<ver>-1.x86_64.rpm` | Linux x86_64 packages |
| `lexn_<ver>_aarch64-unknown-linux-gnu.tar.gz` | Linux aarch64 portable |
| `lexn_<ver>-1_arm64.deb` / `lexn_<ver>-1.aarch64.rpm` | Linux aarch64 packages |
| `lexnm_<ver>_x86_64-unknown-linux-musl.tar.gz` / `…aarch64-unknown-linux-musl.tar.gz` | `lexnm`, static build for Alpine / Docker (update-center product `lexnm`) |
| `lexn_<ver>_aarch64-apple-darwin.tar.gz` / `.pkg` | macOS Apple Silicon |
| `lexn_<ver>_x86_64-pc-windows-msvc.zip` / `.msi` | Windows x64 |
| `release.lexn.json` + `.minisig` | RMS update center (product `lexn`) |
| `release.lexnm.json` + `.minisig` | RMS update center (product `lexnm`) |

Same shape as Memory: portable archives **plus** native installers (`.deb`/`.rpm`/`.pkg`/`.msi`). The macOS binary and `.pkg` are signed and notarized; the workflow fails when the Apple secrets are missing.

After upload the workflow:
1. Notifies `max-ramas/homebrew-tap` (`formula=lexn`)
2. Publishes **only** `lexicon-neo` to crates.io (flatten script; libs stay `publish = false`)

### Suggested release steps
1. Bump `workspace.package.version` if needed; sync CHANGELOG
2. Commit + push `main`
3. Ensure repo secrets: `CARGO_REGISTRY_TOKEN`, `TAP_DISPATCH_TOKEN`, `RELEASE_SIGNING_KEY`, `RELEASE_SIGNING_KEY_PASSWORD`, `UPDATE_CENTER_DEPLOY_KEY`, `MACOS_SIGNING_P12_BASE64` / `_PASSWORD`, `MACOS_INSTALLER_P12_BASE64` / `_PASSWORD`, `APPLE_ID`, `APPLE_APP_PASSWORD`, `APPLE_TEAM_ID`; the public half of the signing key lives in `scripts/release-ci.pub` and in `TRUSTED_KEYS` (`crates/lexn/src/update.rs`), the workflow refuses to publish otherwise
   Never move a tag that was already released: the update center keeps releases immutable
4. Tag `vX.Y.Z` (matching `Cargo.toml`) and push the tag; never move a released tag
5. Wait for Release workflow; verify GH assets (portable + `.deb`/`.rpm`/`.pkg`/`.msi`), crates.io, `brew upgrade lexn`

### Install
```bash
cargo install lexicon-neo --locked
cargo binstall lexicon-neo
brew tap max-ramas/tap && brew install lexn
```

Binary name: `lexn`. See [homebrew.md](homebrew.md).

### Repeated runs and immutable releases

Tag pushes and manual dispatches for the same version share one concurrency group. The plan and publication jobs refuse any tag with an existing GitHub Release, including drafts; API/network errors fail closed. Never rerun a whole release to replace published files. For a new build, bump the patch version. If only crates.io publication failed after a successful GitHub release, rerun that failed job instead.

The update center keeps each product/version immutable. A second signed manifest may differ in timestamps, sequence or rebuilt archive bytes even for the same source commit, and will correctly be rejected. Do not use manual dispatch just because a tag-triggered run is not immediately visible; first inspect authenticated Actions data and wait for event delivery. Recovery of an accidentally overwritten GitHub release must use the original accepted signed manifests and their exact artifact hashes, with explicit owner approval.
