#!/usr/bin/env bash
# Binary size measurements (CI, Linux). cargo-bloat sees only .text, so parser tables
# and other data are measured by comparing whole builds and ELF sections.
#   scripts/size-report.sh [rustc-target]
set -euo pipefail
TARGET="${1:-x86_64-unknown-linux-gnu}"
REPORT="${GITHUB_STEP_SUMMARY:-/dev/stdout}"

row() { # row <label> <env...> -- <cargo args...>
  local label="$1"; shift
  local envs=()
  while [[ "$1" != "--" ]]; do envs+=("$1"); shift; done
  shift
  env "${envs[@]}" CARGO_TARGET_DIR="target/size/$label" \
    cargo build -q -p lexicon-neo --release --locked --target "$TARGET" "$@"
  local bin="target/size/$label/$TARGET/release/lexn"
  local gz
  gz="$(gzip -9c "$bin" | wc -c)"
  echo "| $label | $(stat -c %s "$bin") | $gz |" | tee -a "$REPORT"
}

{ echo "### Binary size, $TARGET"; echo; echo "| build | bytes | gzip -9 |"; echo "| --- | ---: | ---: |"; } | tee -a "$REPORT"
row full CARGO_PROFILE_RELEASE_STRIP=true --
row full-opt-s CARGO_PROFILE_RELEASE_OPT_LEVEL=s --
row full-opt-z CARGO_PROFILE_RELEASE_OPT_LEVEL=z --
row nots CARGO_PROFILE_RELEASE_STRIP=true -- --no-default-features
row nots-opt-s CARGO_PROFILE_RELEASE_OPT_LEVEL=s -- --no-default-features
row nots-opt-z CARGO_PROFILE_RELEASE_OPT_LEVEL=z -- --no-default-features

for variant in full:"" nots:"--no-default-features"; do
  name="${variant%%:*}"; flags="${variant#*:}"
  export CARGO_TARGET_DIR="target/size/bloat-$name"
  echo "::group::cargo bloat --crates ($name)"
  # shellcheck disable=SC2086
  cargo bloat -p lexicon-neo --release --locked --target "$TARGET" $flags --crates -n 60
  echo "::endgroup::"
  echo "::group::largest functions ($name)"
  # shellcheck disable=SC2086
  cargo bloat -p lexicon-neo --release --locked --target "$TARGET" $flags -n 40
  echo "::endgroup::"
  CARGO_PROFILE_RELEASE_STRIP=false cargo build -q -p lexicon-neo --release --locked --target "$TARGET" $flags
  bin="$CARGO_TARGET_DIR/$TARGET/release/lexn"
  echo "::group::ELF sections ($name)"
  size -A -d "$bin"
  echo "::endgroup::"
  echo "::group::largest symbols incl. data ($name)"
  nm --print-size --size-sort --radix=d -C "$bin" | tail -n 60
  echo "::endgroup::"
done
unset CARGO_TARGET_DIR
