#!/usr/bin/env bash
# Publish workspace crates to crates.io in dependency order.
# Package names are lexicon-neo-*; dep aliases keep `use lexn_*` in source.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

ORDER=(
  lexicon-neo-i18n
  lexicon-neo-core
  lexicon-neo-highlight
  lexicon-neo-io
  lexicon-neo-tui
  lexicon-neo
)

publish_one() {
  local crate="$1"
  echo "==> Publishing ${crate}..."
  set +e
  output="$(cargo publish -p "${crate}" --locked 2>&1)"
  status=$?
  set -e
  printf '%s\n' "${output}"
  if [ "${status}" -eq 0 ]; then
    echo "==> ${crate} published."
    return 0
  fi
  if printf '%s\n' "${output}" | grep -q 'already exists on crates.io'; then
    echo "==> ${crate} already on crates.io; continuing."
    return 0
  fi
  return "${status}"
}

for crate in "${ORDER[@]}"; do
  publish_one "${crate}"
  # crates.io index needs a moment before dependents resolve the new version
  sleep 8
done

echo "==> All workspace crates published (or already present)."
