# Release readiness (0.1.0)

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
- [x] Update-center `release.json` (when signing secrets present)
- [x] crates.io publish + Homebrew tap dispatch

### Gaps / known limits
- `app.rs` still a large orchestrator (markup/format extracted; more splits TBD)
- Scenario coverage (emoji, rect blocks, session restore) still thin vs unit count
- Windows: best-effort TTY reclaim; clipboard via PowerShell `Get-Clipboard` / `Set-Clipboard`
- In-app `lexn update` client not shipped yet (install via brew / cargo / GH assets; update center hosts signed manifests)
- Incremental highlight uses Query captures (no injections / locals like full tree-sitter-highlight)

### Release CI

Tag `v*` → `.github/workflows/release.yml`:

| Asset | Target |
| --- | --- |
| `lexn_<ver>_x86_64-unknown-linux-gnu.tar.gz` | Linux x86_64 |
| `lexn_<ver>_aarch64-unknown-linux-gnu.tar.gz` | Linux aarch64 |
| `lexn_<ver>_aarch64-apple-darwin.tar.gz` | macOS Apple Silicon |
| `lexn_<ver>_x86_64-apple-darwin.tar.gz` | macOS Intel |
| `lexn_<ver>_x86_64-pc-windows-msvc.zip` | Windows x64 |
| `release.json` + `.minisig` | RMS update center (product `lexn`) |

Archives contain a binary named `lexn` (plus LICENSE / README / CHANGELOG).

After upload the workflow:
1. Notifies `max-ramas/homebrew-tap` (`formula=lexn`)
2. Publishes workspace crates to crates.io (`lexn-i18n` → … → `lexn`)

### Suggested release steps
1. Bump `workspace.package.version` if needed; sync CHANGELOG
2. Commit + push `main`
3. Ensure repo secrets: `CARGO_REGISTRY_TOKEN`, `TAP_DISPATCH_TOKEN`, `RELEASE_SIGNING_KEY`, `RELEASE_SIGNING_KEY_PASSWORD`, `UPDATE_CENTER_DEPLOY_KEY`
4. Tag `v0.1.0` and push the tag
5. Wait for Release workflow; verify GH assets, crates.io, `brew upgrade lexn`

### Install
```bash
cargo install lexn --locked
cargo binstall lexn
brew tap max-ramas/tap && brew install lexn
```

Binary name: `lexn`. See [homebrew.md](homebrew.md).
