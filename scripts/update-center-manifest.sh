#!/usr/bin/env bash
# Writes and signs release.json for the RMS update center from built archives.
#   scripts/update-center-manifest.sh <version> <artifacts-dir> <out-dir> <rms-release-binary> <key-file> [notes.md]
# Two products, one manifest each: release.json (lexn) and release.lexnm.json (lexnm).
# Every artifact is required: an installed copy must find its platform in the signed manifest.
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
  [[ -n "$f" ]] || { echo "missing artifact: $2" >&2; exit 1; }
  cp "$f" "$OUT/"
  args+=(--artifact "$1=$OUT/$(basename "$f")")
}
add linux/amd64/tar.gz   x86_64-unknown-linux-gnu  tar.gz
add linux/arm64/tar.gz   aarch64-unknown-linux-gnu tar.gz
add darwin/arm64/tar.gz  aarch64-apple-darwin      tar.gz
add windows/amd64/zip    x86_64-pc-windows-msvc    zip

addpkg() { # addpkg <platform/arch/format> <file glob>
  local f
  f="$(find "$ART" -name "$2" -type f | head -n1)"
  [[ -n "$f" ]] || { echo "missing artifact: $1 ($2)" >&2; exit 1; }
  cp "$f" "$OUT/"
  args+=(--artifact "$1=$OUT/$(basename "$f")")
}
addpkg darwin/arm64/pkg  "lexn_${VERSION}_aarch64-apple-darwin.pkg"
addpkg windows/amd64/msi "lexn_${VERSION}_x86_64-pc-windows-msvc.msi"
addpkg linux/amd64/deb   "lexn_${VERSION}-1_amd64.deb"
addpkg linux/arm64/deb   "lexn_${VERSION}-1_arm64.deb"
addpkg linux/amd64/rpm   "lexn_${VERSION}-1.x86_64.rpm"
addpkg linux/arm64/rpm   "lexn_${VERSION}-1.aarch64.rpm"

[[ ${#args[@]} -gt 0 ]] || { echo "no archives found in $ART" >&2; exit 1; }

notes=()
if [[ -n "$NOTES" ]]; then notes=(--notes-file "$NOTES"); fi
"$TOOL" manifest --product lexn --version "$VERSION" --channel stable \
  --key "$KEY" "${notes[@]}" "${args[@]}" --out "$OUT"

# lexnm: rms-release always writes release.json, so build it aside and rename.
mini=()
for pair in amd64:x86_64-unknown-linux-musl arm64:aarch64-unknown-linux-musl; do
  name="lexnm_${VERSION}_${pair#*:}.tar.gz"
  f="$(find "$ART" -name "$name" -type f | head -n1)"
  [[ -n "$f" ]] || { echo "missing artifact: $name" >&2; exit 1; }
  cp "$f" "$OUT/"
  mini+=(--artifact "linux/${pair%%:*}/tar.gz=$OUT/$name")
done
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
"$TOOL" manifest --product lexnm --version "$VERSION" --channel stable \
  --key "$KEY" "${notes[@]}" "${mini[@]}" --out "$TMP"
cp "$TMP/release.json" "$OUT/release.lexnm.json"
cp "$TMP/release.json.minisig" "$OUT/release.lexnm.json.minisig"
