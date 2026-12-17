#!/bin/bash
# One song from Load to the scores in the real app, on the displays and then in single-screen mode: an invisible session with
# three screens, a silent output, and a microphone that hears this output (the song is sung by a generated voice). Linux with
# PipeWire only. No real output and no real microphone is used.
#   tools/song-check.sh <program> <work folder> [more arguments for the program]
# The work folder is emptied. Pictures of all screens, side by side, are in it. Environment: SONGS (a folder instead of the
# made song), CHECK_PART.
set -u
APP=$(realpath "$1") W=$2; shift 2
HERE=$(cd "$(dirname "$0")" && pwd)
rm -rf "$W"; mkdir -p "$W/data/settings" "$W/check"; W=$(cd "$W" && pwd)
[ -n "${SONGS:-}" ] || { SONGS=$W/songs; python3 "$HERE/song-check-song.py" "$SONGS/Nobody - Twenty seconds"; }
modules=()
trap 'for module in "${modules[@]}"; do pactl unload-module "$module"; done' EXIT
modules+=("$(pactl load-module module-null-sink sink_name=uk_check rate=48000 channels=2)")
modules=("$(pactl load-module module-remap-source master=uk_check.monitor source_name=uk_check_mic source_properties=device.description=uk_check_mic)" "${modules[@]}")
out='{"mpvDeviceId":"pipewire/uk_check","deviceChannels":2,"channelOffset":0,"gain":0.8,"name":"uk_check"}'
echo "{\"game\":$out,\"preview\":$out,\"latencyMs\":{}}" > "$W/data/settings/outputs.json"
place() { printf '{"x":%s,"y":0,"width":960,"height":540,"mode":"FullScreen","screenX":%s,"screenY":0}' "$1" "$1"; }
echo "{\"beamer1\":{\"id\":\"Beamer1\",\"playerIds\":[],\"placement\":$(place 1920)},\"beamer2\":{\"id\":\"Beamer2\",\"playerIds\":[],\"placement\":$(place 3840)},\"singleScreen\":\"Off\"}" > "$W/data/settings/displays.json"

cat > "$W/inside.sh" <<'INSIDE'
#!/bin/bash
# In the session: <here> <work folder> <program and its arguments>. A picture for every report "step-…"
HERE=$1 W=$2; shift 2
"$@" > "$W/app.log" 2>&1 & app=$!
while kill -0 $app 2>/dev/null; do
  for step in "$W"/check/step-*.json; do
    name=$(basename "$step" .json)
    [ -e "$step" ] && [ ! -e "$W/$name.png" ] && python3 "$HERE/screens-shot.py" "$W/$name.png" 2>> "$W/shots.log"
  done
  sleep 0.1
done
wait $app; echo "$?" > "$W/exit"
INSIDE
chmod +x "$W/inside.sh"
real=$XDG_RUNTIME_DIR
KWIN_ARGS="--output-count 3" KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 PIPEWIRE_RUNTIME_DIR=$real PULSE_SERVER=unix:$real/pulse/native \
  timeout 260 "$HERE/nested.sh" "$W/inside.sh" "$HERE" "$W" "$APP" --data-dir "$W/data" --songs "$SONGS" --usdb-url http://127.0.0.1:9 \
  --check "$W/check" --check-part "${CHECK_PART:-song}" --check-seconds 220 --check-sound "$@" > "$W/session.log" 2>&1
echo "exit $(cat "$W/exit" 2>/dev/null || echo none)"
pgrep -f -- "--data-dir $W/data" > /dev/null && echo "still running" && exit 1
[ "$(cat "$W/exit" 2>/dev/null)" = 0 ]
