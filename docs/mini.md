# lexnm — Lexicon Neo Mini

The same editor as `lexn`, built to be small: one static musl binary for Alpine
and Docker, x86_64 and aarch64.

## What differs from `lexn`

| | `lexn` | `lexnm` |
| --- | --- | --- |
| Syntax highlighting | tree-sitter grammars | a small built-in scanner for the same languages: comments, strings, numbers, keywords; no grammar |
| `--check-update` | built-in HTTPS client | runs the system `curl`, else `wget` (BusyBox is enough) |
| Optimisation | speed (`opt-level` 3) | size (`opt-level` z) |

Everything else is the same code: editor, file manager, menus, git gutter, diff,
wiki, Markdown preview, `.lex` code pages, macros, hex view, sessions, crash
recovery. Both binaries use `~/.config/lexn/`.

`lexnm` is its own product on the update center, with its own signed manifest
(`release.lexnm.json`). The update check trusts the same thing in both: the release manifest must carry a
minisign signature from a key compiled into the binary. In `lexnm` the transport
(including TLS certificate checking) is whatever the system tool provides.

## Size

Release builds for musl, measured in CI, bytes. Archives also hold the license,
README and changelog.

| | x86_64 | aarch64 |
| --- | ---: | ---: |
| `lexnm` binary | 2 196 456 | 1 839 536 |
| `lexnm` archive | 1 028 750 | 967 828 |
| `lexn` binary before this work | 19 986 256 | not measured |

Most of the difference is the tree-sitter parse tables (about 15 MB), then the
TLS client (about 1.7 MB). `.github/workflows/size.yml` (run by hand) repeats
the measurement.

## In a Dockerfile

```dockerfile
FROM alpine:3.22
ADD lexnm_<version>_x86_64-unknown-linux-musl.tar.gz /opt/lexnm/
RUN ln -s /opt/lexnm/lexnm /usr/local/bin/lexnm
```

`ADD` unpacks a local archive; [README → Download](../README.md#download) shows the same with the
latest release fetched from the update center. The binary needs no packages (the git gutter and
diff use `git` when it is installed). Run it with a
terminal: `docker run -it … lexnm file`.

## Install from crates.io

```bash
cargo install lexicon-neo --locked --target x86_64-unknown-linux-musl \
  --profile mini --no-default-features --features mini --bin lexnm
```

## Build

```bash
rustup target add x86_64-unknown-linux-musl
scripts/build-mini.sh <version> x86_64-unknown-linux-musl dist
```

or directly:

```bash
cargo build -p lexicon-neo --profile mini --no-default-features --features mini --bin lexnm
```

Cargo features only add up, so `--no-default-features` is required: without it
the result contains tree-sitter and the TLS client. Neither is linked into
`lexnm`, so no C cross compiler is needed. CI builds and tests both targets and
runs the packed binary in a stock Alpine container.
