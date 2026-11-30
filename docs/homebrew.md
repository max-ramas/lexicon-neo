# Homebrew (max-ramas/tap)

Shared tap: [max-ramas/homebrew-tap](https://github.com/max-ramas/homebrew-tap) → `brew tap max-ramas/tap`.

```bash
brew tap max-ramas/tap
brew install lexn
lexn --version
```

## How updates work

1. Tag `v*` on `lexicon-neo` runs `.github/workflows/release.yml`
2. End of the release job fires `repository_dispatch` → `homebrew-tap` `update-formula.yml`
3. That workflow downloads the darwin-arm64 / linux-x86_64 / linux-arm64 archives, hashes them, and patches [`Formula/lexn.rb`](https://github.com/max-ramas/homebrew-tap/blob/main/Formula/lexn.rb)

Requires secret `TAP_DISPATCH_TOKEN` on the product repo (classic PAT with `repo` scope; same token as other RMS products).

## Manual install from a release asset

```bash
curl -L -o lexn.tar.gz \
  "https://github.com/max-ramas/lexicon-neo/releases/download/v0.1.1/lexn_0.1.1_aarch64-apple-darwin.tar.gz"
tar -xzf lexn.tar.gz
install -m 755 lexn ~/.local/bin/lexn
```

## Formula notes

- Bottle binary inside the archive is named **`lexn`**
- macOS Intel is not bottled in the tap yet (see formula `odie`); use `cargo install lexicon-neo` or Linux/Windows packages from GitHub Releases
- License: AGPL-3.0-only
