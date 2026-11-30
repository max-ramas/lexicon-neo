#!/usr/bin/env bash
# Emit GitHub / update-center notes for a given version from CHANGELOG.md.
#   scripts/release-notes.sh <version>
set -euo pipefail
VERSION="${1:?version}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CHANGELOG="${ROOT}/CHANGELOG.md"

if [[ ! -f "$CHANGELOG" ]]; then
  echo "lexn ${VERSION}"
  exit 0
fi

python3 - "$CHANGELOG" "$VERSION" <<'PY'
import re, sys
path, version = sys.argv[1], sys.argv[2]
text = open(path, encoding="utf-8").read()
# ## [0.1.0] — date, falling back to ## [Unreleased]
def section(name):
    return re.search(
        rf"^## \[{re.escape(name)}\][^\n]*\n(.*?)(?=^## \[|\Z)", text, re.M | re.S
    )
m = section(version) or section("Unreleased")
if not m:
    print(f"lexn {version}")
    sys.exit(0)
body = m.group(1).strip()
print(f"## lexn {version}\n")
print(body if body else f"Release {version}.")
PY
