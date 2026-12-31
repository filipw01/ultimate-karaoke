#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
if [[ -z ${HEAVY_HELD:-} ]]; then exec tools/heavy.sh tools/linux/verify.sh "$@"; fi
work=$(mktemp -d)
cleanup() {
  if [[ -n ${pid:-} ]]; then kill "$pid" || true; wait "$pid" || true; fi
  rm -rf "$work"
}
trap cleanup EXIT
image="$PWD/local/Ultimate-Karaoke-x86_64.AppImage"
export HOME=$work/home APPDIR="$work/squashfs-root"
mkdir -p "$HOME" "$work/data/settings"
(cd "$work" && "$image" --appimage-extract >/dev/null)
usr=$APPDIR/usr
[[ $(cat "$usr/VERSION") == "$1 $(git rev-parse HEAD)" ]]
export PATH="$usr/bin:/usr/bin:/bin" LD_LIBRARY_PATH="$usr/lib" PYTHONDONTWRITEBYTECODE=1 PYTHONNOUSERSITE=1
export NUMBA_CACHE_DIR="$work/numba"
unset PYTHONPATH PYTHONHOME
python="$usr/python/bin/python3.12"
ffmpeg -version >/dev/null
ffprobe -version >/dev/null
yt-dlp --version
"$python" -c 'import ctypes, torchcodec, whisperx, demucs, onnxruntime, fastapi
import os
for name in ("libmpv.so.2", "libportaudio.so.2"):
    ctypes.CDLL(name)
    assert os.path.join(os.environ["LD_LIBRARY_PATH"], name) in open("/proc/self/maps").read()'
port=$("$python" -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
(
  cd "$usr/backend"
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
echo '{"port":18979,"autoStart":false}' > "$work/data/settings/songbook.json"
rm -rf "$work/squashfs-root"
unset LD_LIBRARY_PATH APPDIR APPIMAGE
export PATH=/usr/bin:/bin LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1
tools/own-sound.sh xvfb-run -a -s '-screen 0 1920x1080x24' dbus-run-session -- \
  "$image" --appimage-extract-and-run --data-dir "$work/data" --check "$work/results" --check-part smoke --check-seconds 60
cat "$work/results/check.json"
jq -e --arg version "${1#v}" '.version == $version and .problems == []' "$work/results/check.json"
