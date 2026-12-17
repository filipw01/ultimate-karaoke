#!/bin/bash
# The songbook's phones against the real app, with invented songs, silent, in a desktop and on a sound server of its own.
#   tools/phones-check.sh <program> <work folder, is emptied>
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
[ -n "${UK_OWN_SOUND:-}" ] || exec "$HERE/../../../tools/own-sound.sh" "$0" "$@"
APP=$1 W=$2
rm -rf "$W"; mkdir -p "$W/data/settings"; W=$(cd "$W" && pwd)
"$HERE/evening-songs.py" "$W/songs"
OUT='{"mpvDeviceId":"auto","deviceChannels":2,"channelOffset":0,"gain":0}'
echo "{\"game\":$OUT,\"preview\":$OUT,\"latencyMs\":{}}" > "$W/data/settings/outputs.json"
python3 "$HERE/phone.py" "$W/data/settings/songbook.json" > "$W/phone.log" 2>&1 & PHONE=$!
WIDTH=1920 HEIGHT=1080 timeout 200 "$HERE/nested.sh" "$APP" --data-dir "$W/data" --songs "$W/songs" --engine-folder /nowhere \
  --usdb-url http://127.0.0.1:9 --check "$W/check" --check-sound --check-part phones --check-seconds 180 > "$W/app.log" 2>&1
APP_CODE=$?
kill $PHONE 2> /dev/null; wait $PHONE; PHONE_CODE=$?
cat "$W/phone.log" "$W/check/check.json"
# The window lists only singers with a microphone, and here there is none
grep -q '"singerName": "Ola"' "$W/data/settings/players.json"; NAMED=$?
echo "the app: $APP_CODE, the phone: $PHONE_CODE, the singer's name: $NAMED"
[ $APP_CODE = 0 ] && [ $PHONE_CODE = 0 ] && [ $NAMED = 0 ]
