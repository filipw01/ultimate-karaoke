#!/bin/bash
# What saving one moved note does to EVERY chart of a collection, through the real engine and the editor's own code, without
# a window. The collection is only read: the charts are copied, and beside them lie tiny stand-ins for the other files.
#   tools/every-chart.sh <folder of songs> <work folder>
# Run it without a network: for a song without a video the engine looks for one on YouTube.
set -eu
SONGS=$1 W=$2; HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../../.." && pwd); PORT=${PORT:-8391}
rm -rf "$W"; mkdir -p "$W/stand-ins"; W=$(cd "$W" && pwd)
ff() { ffmpeg -v error -y "$@"; }
ff -f lavfi -i anullsrc=r=44100:cl=mono -t 1 -q:a 9 "$W/stand-ins/sound.mp3"
ff -f lavfi -i color=black:s=16x16:r=5 -t 1 "$W/stand-ins/video.mp4"
ff -f lavfi -i color=black:s=16x16 -frames:v 1 "$W/stand-ins/picture.jpg"
python3 - "$SONGS" "$W" <<'P'
import shutil, sys
from pathlib import Path
songs, work = map(Path, sys.argv[1:])
kinds = {".mp3": "sound.mp3", ".ogg": "sound.mp3", ".m4a": "sound.mp3", ".wav": "sound.mp3", ".flac": "sound.mp3", ".opus": "sound.mp3",
         ".jpg": "picture.jpg", ".jpeg": "picture.jpg", ".png": "picture.jpg", ".webp": "picture.jpg"}
for path in songs.rglob("*"):
    to = work / "library" / path.relative_to(songs)
    if path.is_file():
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path if path.suffix.lower() == ".txt" else work / "stand-ins" / kinds.get(path.suffix.lower(), "video.mp4"), to)
P
cp -a "$W/library" "$W/before"
cd "$ROOT/creator/backend"
"$ROOT/.venv/bin/python" main.py --ask-before-downloads --port "$PORT" --data-dir "$W/data" > "$W/engine.log" 2>&1 & ENGINE=$!
trap 'kill $ENGINE 2>/dev/null' EXIT
node "$HERE/every-chart.ts" "http://127.0.0.1:$PORT" "$W/library"
python3 "$HERE/chart-diff.py" --all "$W/before" "$W/library" > "$W/result.txt" || true
(cd "$W/before" && find . -type f | sort) > "$W/files-before.txt"; (cd "$W/library" && find . -type f | sort) > "$W/files-after.txt"
echo "files that are new or gone: $(diff "$W/files-before.txt" "$W/files-after.txt" | grep -c '^[<>]' || true)"
cat "$W/result.txt"
