#!/bin/bash
# Mount the shipping image and exercise a copy with a temporary home.
set -euo pipefail
cd "$(dirname "$0")/../.."
dmg=${1:?Pass the path to the release DMG relative to the repository root}
if [[ -z ${HEAVY_HELD:-} ]]; then
  exec tools/heavy.sh tools/mac/verify.sh "$dmg"
fi
work=$(mktemp -d "$PWD/local/verify.XXXXXX")
mount="$work/mount"
cleanup() {
  if [[ -n ${pid:-} ]]; then
    kill "$pid" 2>/dev/null || true
    wait "$pid" || true
  fi
  if [[ -n ${attached:-} ]]; then hdiutil detach "$mount" || return 1; fi
  rm -rf "$work"
}
trap cleanup EXIT
hdiutil verify -quiet "$dmg"
hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$dmg"
attached=1
[[ $(readlink "$mount/Applications") == /Applications ]]
bundles=("$mount"/*.app)
app="$work/$(basename "${bundles[0]}")"
ditto "${bundles[0]}" "$app"
hdiutil detach "$mount"
attached=
export HOME="$work/home" PATH=/usr/bin:/bin:/usr/sbin:/sbin
mkdir "$HOME"
resources="$app/Contents/Resources"
export PATH="$resources/natives:$PATH"
codesign --verify --deep --strict "$app"
ffmpeg -version >/dev/null
ffprobe -version >/dev/null
yt-dlp --version
python="$resources/python/bin/python3.12"
export PYTHONDONTWRITEBYTECODE=1 PYTHONNOUSERSITE=1
unset PYTHONHOME PYTHONPATH
"$python" -c 'import ctypes, sys
for name in ("libmpv.2.dylib", "libportaudio.2.dylib"):
    ctypes.CDLL(sys.argv[1] + "/" + name)' "$app/Contents/Frameworks"
DYLD_LIBRARY_PATH="$resources/codec" "$python" -c 'import torchcodec, whisperx, demucs, onnxruntime, fastapi'
port=$("$python" -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
(
  cd "$resources/backend"
  export DYLD_LIBRARY_PATH="$resources/codec"
  exec "$python" main.py --port "$port" --data-dir "$work/engine" --ask-before-downloads --hold-on-refusal
) > "$work/log" 2>&1 &
pid=$!
for i in {1..60}; do
  if curl -fs "http://127.0.0.1:$port/api/health" > "$work/health"; then break; fi
  if ! kill -0 "$pid" 2>/dev/null || [[ $i == 60 ]]; then tail -30 "$work/log"; exit 1; fi
  sleep 1
done
"$python" -c 'import json,sys
health = json.load(open(sys.argv[1]))
assert health["status"] == "ok" and health["pid"] == int(sys.argv[2]) and health["asks_before_downloads"]' "$work/health" "$pid"
kill "$pid"
wait "$pid" || true
pid=
tools/mac/check.sh "$app"
codesign --verify --deep --strict "$app"
