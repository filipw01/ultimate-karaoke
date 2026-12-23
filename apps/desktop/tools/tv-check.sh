#!/bin/bash
# The TV's window with the keyboard alone (src/tv/check-tv.ts): invented songs, silent, in a desktop and on a sound server
# of its own. Pictures of every state in <work folder>/check.
#   tools/tv-check.sh <program> <work folder, is emptied>
# PART=frames: instead, all changes between the places, looked at in every frame (src/shell/check-frames.ts).
# PART=songs: instead, the place Songs with 671 songs: how it scrolls and searches, and all it can do (src/library/check-songs.ts).
# CHECK_ALSO=pl: every picture also in Polish, as pl-<name>.png.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
[ -n "${UK_OWN_SOUND:-}" ] || exec "$HERE/../../../tools/own-sound.sh" "$0" "$@"
APP=$1 W=$2
rm -rf "$W"; mkdir -p "$W/data/settings"; W=$(cd "$W" && pwd)
"$HERE/evening-songs.py" "$W/songs" $([ "${PART:-}" = songs ] && echo --also 630)
OUT='{"mpvDeviceId":"auto","deviceChannels":2,"channelOffset":0,"gain":0}'
echo "{\"game\":$OUT,\"preview\":$OUT,\"latencyMs\":{}}" > "$W/data/settings/outputs.json"
WIDTH=1920 HEIGHT=1080 timeout 200 "$HERE/nested.sh" "$APP" --data-dir "$W/data" --songs "$W/songs" --engine-folder /nowhere \
  --usdb-url http://127.0.0.1:9 --check "$W/check" --check-sound --check-part "${PART:-tv}${CHECK_ALSO:++$CHECK_ALSO}" --check-seconds 180 > "$W/app.log" 2>&1
CODE=$?
cat "$W/check/check.json"
echo "the app: $CODE"
exit $CODE
