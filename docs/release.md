# Release readiness (0.2.0)

## Verdict: **early beta / dogfood** — not yet for irreplaceable documents without backups

Character and architecture are solid; reliability work is catching up (atomic save, safe project-replace, multicursor undo). Prefer dogfooding over trusting sole copies of important files.

### Green
- [x] `cargo test --workspace` / `clippy -D warnings`
- [x] Atomic save (`write_atomic` temp → rename)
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
