#!/usr/bin/env bash
# Writes and signs release.json for the RMS update center from built archives.
#   scripts/update-center-manifest.sh <version> <artifacts-dir> <out-dir> <rms-release-binary> <key-file> [notes.md]
set -euo pipefail
VERSION="${1:?version}"
ART="${2:?artifacts dir}"
OUT="${3:?out dir}"
TOOL="${4:?rms-release}"
KEY="${5:?key file}"
NOTES="${6:-}"
mkdir -p "$OUT"

args=()
add() { # add <platform/arch/format> <rustc-target> <ext>
  local f
  f="$(find "$ART" -name "lexn_${VERSION}_$2.$3" -type f | head -n1)"
  [[ -n "$f" ]] || { echo "skip $2 (not built)"; return 0; }
  cp "$f" "$OUT/"
  args+=(--artifact "$1=$OUT/$(basename "$f")")
}
add linux/amd64/tar.gz   x86_64-unknown-linux-gnu  tar.gz
add linux/arm64/tar.gz   aarch64-unknown-linux-gnu tar.gz
add darwin/arm64/tar.gz  aarch64-apple-darwin      tar.gz
add darwin/amd64/tar.gz  x86_64-apple-darwin       tar.gz
add windows/amd64/zip    x86_64-pc-windows-msvc    zip

[[ ${#args[@]} -gt 0 ]] || { echo "no archives found in $ART" >&2; exit 1; }

notes=()
if [[ -n "$NOTES" ]]; then notes=(--notes-file "$NOTES"); fi
"$TOOL" manifest --product lexn --version "$VERSION" --channel stable \
  --key "$KEY" "${notes[@]}" "${args[@]}" --out "$OUT"
