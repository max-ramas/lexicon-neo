#!/usr/bin/env bash
# Publish ONLY lexicon-neo to crates.io (Memory-style flatten).
#
# Workspace members stay path-only with publish = false.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/lexicon-neo-publish.XXXXXX")"
cleanup() {
  rm -rf "${STAGE}"
}
trap cleanup EXIT

echo "==> Flattening workspace into single-package staging tree..."
python3 "${ROOT}/scripts/flatten-for-crates-io.py" "${ROOT}" "${STAGE}"

cd "${STAGE}"
echo "==> Generating Cargo.lock for staging tree..."
cargo generate-lockfile

echo "==> Verifying flattened package builds..."
cargo build --release -q

echo "==> Verifying the mini profile of the flattened package..."
cargo build --profile mini --no-default-features --features mini --bin lexnm -q

if [ "${DRY_RUN:-}" = "1" ]; then
  echo "==> Dry run: packaging lexicon-neo without publishing..."
  cargo publish --locked --allow-dirty --dry-run
  exit 0
fi

echo "==> Publishing lexicon-neo only..."
set +e
output="$(cargo publish --locked --allow-dirty 2>&1)"
rc=$?
set -e
printf '%s\n' "${output}"
if [ "${rc}" -eq 0 ]; then
  echo "==> lexicon-neo published."
  exit 0
fi
if printf '%s\n' "${output}" | grep -q 'already exists on crates.io'; then
  echo "==> lexicon-neo already on crates.io; nothing to do."
  exit 0
fi
exit "${rc}"
