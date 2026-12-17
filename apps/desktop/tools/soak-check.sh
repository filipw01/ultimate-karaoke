#!/bin/bash
# An evening without a break in the real app, in the invisible session of song-check.sh with its silent output and its
# generated voice: songs back to back from a small made library (with video, without, from YouTube), with previews, pauses,
# skips, songs stopped early, displays closed and opened, and the single-screen mode. YouTube is a server on this computer
# (youtube-stand-in.py); nothing is asked of the real one. Every minute the app is measured from inside and from outside.
#   tools/soak-check.sh <program> <work folder> [minutes, 60 if left out]
# The work folder is emptied. The numbers are in samples.jsonl and run/check; tools/soak-report.py prints them, also while it runs.
set -u
APP=$(realpath "$1") W=$2 MINUTES=${3:-60}
HERE=$(cd "$(dirname "$0")" && pwd)
rm -rf "$W"; mkdir -p "$W"; W=$(cd "$W" && pwd)
make() { python3 "$HERE/song-check-song.py" "$W/songs/Nobody - $1" --title "$1" "${@:2}" || exit 2; }
make "Short with video"
make "Long with video" --seconds 100
make "Only sound" --seconds 84 --no-video
make "From YouTube" --seconds 116 --youtube "$W/youtube"
# An address lasts 25 minutes here and the app stops using it 15 earlier: it has to look the video up again and again
python3 "$HERE/youtube-stand-in.py" "$W/youtube" 25 & youtube=$!
trap 'kill $youtube $sampler 2>/dev/null' EXIT
python3 "$HERE/soak-samples.py" "$W" & sampler=$!
sleep 1
SONGS=$W/songs PROGRAMS=$W/youtube MORE_SECONDS=$((MINUTES * 60 + 300)) CHECK_PART=soak-$MINUTES "$HERE/song-check.sh" "$APP" "$W/run"
result=$?
echo "lookups: $(wc -l < "$W/youtube/lookups.log")"
left=$(pgrep -af -- "$W/run" | grep -v pgrep)
[ -z "$left" ] || { echo "STILL RUNNING: $left"; result=1; }
# The sampler ends with the app, after it has looked which of its programs are still there
wait $sampler || result=1
python3 "$HERE/soak-report.py" "$W"
exit $result
