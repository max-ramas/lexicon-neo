#!/usr/bin/env bash
# Builds lexnm (docs/mini.md) for a musl target and packs it.
#   scripts/build-mini.sh <version> <rustc-target> <out-dir>
set -euo pipefail
VERSION="${1:?version}"
TARGET="${2:?rustc target}"
OUT="${3:?out dir}"
FEATURES=(--no-default-features --features mini)

# The point of the mini build: no tree-sitter, no TLS stack (so no C compiler).
TREE="$(cargo tree -p lexicon-neo "${FEATURES[@]}" --target "$TARGET" --locked -e normal --prefix none)"
if grep -E '^(tree-sitter|ureq|rustls|ring) |^tree-sitter-' <<<"$TREE"; then
  echo "error: the mini build must not link these crates" >&2
  exit 1
fi

cargo build -p lexicon-neo --locked --target "$TARGET" --profile mini "${FEATURES[@]}" --bin lexnm
BIN="${CARGO_TARGET_DIR:-target}/$TARGET/mini/lexnm"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp "$BIN" LICENSE README.md CHANGELOG.md "$STAGE/"
mkdir -p "$OUT"
tar -C "$STAGE" -czf "$OUT/lexnm_${VERSION}_${TARGET}.tar.gz" lexnm LICENSE README.md CHANGELOG.md
ls -l "$BIN" "$OUT/lexnm_${VERSION}_${TARGET}.tar.gz"
