#!/usr/bin/env bash
# Binary size measurements (CI, Linux): lexn against lexnm. cargo-bloat sees only .text, so parser tables
# and other data are measured by comparing whole builds and ELF sections.
#   scripts/size-report.sh [rustc-target]
set -euo pipefail
TARGET="${1:-x86_64-unknown-linux-gnu}"
REPORT="${GITHUB_STEP_SUMMARY:-/dev/stdout}"

row() { # row <label> <bin name> <profile> <env...> -- <cargo args...>
  local label="$1" name="$2" profile="$3"; shift 3
  local envs=(CARGO_TARGET_DIR="target/size/$label")
  while [[ "$1" != "--" ]]; do envs+=("$1"); shift; done
  shift
  env "${envs[@]}" cargo build -q -p lexicon-neo --locked --target "$TARGET" \
    --profile "$profile" --bin "$name" "$@"
  local bin="target/size/$label/$TARGET/$profile/$name"
  echo "| $label | $(stat -c %s "$bin") | $(gzip -9c "$bin" | wc -c) |" | tee -a "$REPORT"
}

MINI=(--no-default-features --features mini)
{ echo "### Binary size, $TARGET"; echo; echo "| build | bytes | gzip -9 |"; echo "| --- | ---: | ---: |"; } | tee -a "$REPORT"
row "lexn (release)" lexn release --
row "no tree-sitter, opt 3" lexn release -- --no-default-features --features builtin-tls
row "no tree-sitter, no TLS, opt 3" lexn release -- --no-default-features
row "mini features, opt 3" lexnm release -- "${MINI[@]}"
row "mini features, opt s" lexnm mini CARGO_PROFILE_MINI_OPT_LEVEL=s -- "${MINI[@]}"
row "lexnm (mini profile, opt z)" lexnm mini -- "${MINI[@]}"

# What is left in lexnm.
export CARGO_TARGET_DIR="target/size/bloat"
bloat=(cargo bloat -p lexicon-neo --locked --target "$TARGET" --profile mini --bin lexnm "${MINI[@]}")
echo "::group::cargo bloat --crates (mini)"
"${bloat[@]}" --crates -n 60
echo "::endgroup::"
echo "::group::largest functions (mini)"
"${bloat[@]}" -n 50
echo "::endgroup::"
CARGO_PROFILE_MINI_STRIP=false cargo build -q -p lexicon-neo --locked --target "$TARGET" \
  --profile mini --bin lexnm "${MINI[@]}"
bin="$CARGO_TARGET_DIR/$TARGET/mini/lexnm"
echo "::group::ELF sections (mini)"
size -A -d "$bin"
echo "::endgroup::"
echo "::group::largest symbols incl. data (mini)"
nm --print-size --size-sort --radix=d -C "$bin" | tail -n 60
echo "::endgroup::"
echo "::group::symbol bytes per crate, code and data (mini)"
nm --print-size --radix=d -C "$bin" \
  | awk '$3 ~ /^[tTrRdD]$/ { name=$4; sub(/^<+/, "", name); sub(/::.*/, "", name); s[name]+=$2 } END { for (n in s) print s[n], n }' \
  | sort -rn | head -n 40
echo "::endgroup::"
unset CARGO_TARGET_DIR
echo "::group::who pulls what (mini)"
cargo tree -p lexicon-neo "${MINI[@]}" --target "$TARGET" -e normal
echo "::endgroup::"
