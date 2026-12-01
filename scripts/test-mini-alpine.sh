#!/usr/bin/env bash
# Runs a packed lexnm inside a stock Alpine container (CI, needs docker).
#   scripts/test-mini-alpine.sh <lexnm archive> [--check-update]
set -euo pipefail
ARCHIVE="${1:?archive}"
IMAGE="${ALPINE_IMAGE:-alpine:3.22}"
WORK="$(mktemp -d)"
tar -C "$WORK" -xzf "$ARCHIVE"
printf '# Title\n\nfn main() {}\n' > "$WORK/note.md"
: > "$WORK/typed.txt"
chmod 666 "$WORK/typed.txt" "$WORK/note.md"
chmod 755 "$WORK"

run() { docker run --rm -v "$WORK:/work" -w /work "$IMAGE" "$@"; }

docker pull -q "$IMAGE"
run ./lexnm --version | grep -F 'lexnm — Lexicon Neo'
run ./lexnm --help | grep -F 'Usage: lexnm'
run ./lexnm --list-themes | grep -F lexicon-blue
run ./lexnm --to-md note.md | grep -F '# Title'
# Static: no dynamic loader requested.
if readelf -l "$WORK/lexnm" | grep -F INTERP; then
  echo "error: lexnm asks for a dynamic loader" >&2
  exit 1
fi

# The editor itself: type, save (Ctrl+S), quit (Ctrl+Q) through a real terminal.
python3 - "$WORK" "$IMAGE" <<'PY'
import os, pty, select, sys, time

work, image = sys.argv[1], sys.argv[2]
pid, fd = pty.fork()
if pid == 0:
    os.execvp("docker", [
        "docker", "run", "--rm", "-it", "-e", "TERM=xterm-256color", "-e", "HOME=/tmp",
        "-v", f"{work}:/work", "-w", "/work", image,
        "sh", "-c", "stty rows 30 cols 100; exec ./lexnm typed.txt",
    ])

screen = bytearray()

def pump(seconds):
    end = time.time() + seconds
    while time.time() < end:
        if select.select([fd], [], [], 0.2)[0]:
            try:
                data = os.read(fd, 65536)
            except OSError:
                return
            if not data:
                return
            screen.extend(data)
            # Answer cursor position requests, as a terminal would.
            if b"\x1b[6n" in data:
                os.write(fd, b"\x1b[1;1R")

pump(6)
for key in (b"hello from alpine", b"\x13", b"\x11"):
    os.write(fd, key)
    pump(2)
# The container takes a moment to go away after lexnm exits.
done, status = 0, 0
deadline = time.time() + 30
while not done and time.time() < deadline:
    pump(1)
    done, status = os.waitpid(pid, os.WNOHANG)
if not done:
    os.kill(pid, 9)
    sys.exit("lexnm did not quit:\n" + screen[-2000:].decode(errors="replace"))
text = open(os.path.join(work, "typed.txt"), encoding="utf-8").read()
assert os.waitstatus_to_exitcode(status) == 0, status
assert text.startswith("hello from alpine"), repr(text)
print("editor: typed, saved and quit")
PY

# Live check against update.rms-ds.com through BusyBox wget (the image has no curl).
if [[ "${2:-}" == "--check-update" ]]; then
  run sh -c '! command -v curl'
  run ./lexnm --check-update | tee "$WORK/update.log"
  # The last form: the product has no published release yet.
  grep -E 'lexnm [0-9.]+ (is up to date|is available)|has no release for linux/' "$WORK/update.log"
fi
rm -rf "$WORK"
