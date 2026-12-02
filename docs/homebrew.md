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
curl -fL -o lexn.tar.gz \
  "https://update.rms-ds.com/get/lexn/tar.gz?platform=darwin&arch=arm64&src=docs"
tar -xzf lexn.tar.gz
mkdir -p ~/.local/bin
install -m 755 lexn ~/.local/bin/lexn
```

## Formula notes

- Bottle binary inside the archive is named **`lexn`**
- macOS Intel is not bottled in the tap yet (see formula `odie`); build from source with Rust 1.90+ (`cargo install lexicon-neo --locked`); Linux/Windows packages do not run on macOS
- License: AGPL-3.0-only
