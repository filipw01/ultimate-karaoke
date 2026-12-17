#!/bin/bash
# The singers' displays in an invisible session with three screens (KWin, Linux only): they open fullscreen where they were, one
# loses its screen and gets it back, and nothing is left afterwards.
#   tools/displays-check.sh <program> <work folder>
# CLICK: a program that clicks at "x,y" in the session (spikes/s1-video-layer: kwin-click), to see that the pages get clicks.
# The work folder is emptied. Pictures of all screens, side by side, are in it.
set -u
APP=$(realpath "$1") W=$2; shift 2
HERE=$(cd "$(dirname "$0")" && pwd)
rm -rf "$W"; mkdir -p "$W/data/settings" "$W/check" "$W/songs"; W=$(cd "$W" && pwd)
place() { printf '{"x":%s,"y":0,"width":960,"height":540,"mode":"FullScreen","screenX":%s,"screenY":0}' "$1" "$1"; }
cat > "$W/data/settings/displays.json" <<JSON
{"beamer1":{"id":"Beamer1","playerIds":[],"placement":$(place 1920)},"beamer2":{"id":"Beamer2","playerIds":[],"placement":$(place 3840)},"singleScreen":"Automatic"}
JSON

cat > "$W/inside.sh" <<'INSIDE'
#!/bin/bash
# In the session: <here> <work folder> <program and its arguments>
HERE=$1 W=$2; shift 2
"$@" > "$W/app.log" 2>&1 & app=$!
step() { until [ -e "$W/check/step-$1.json" ]; do sleep 0.1; kill -0 $app 2>/dev/null || return 1; done; }
shot() { python3 "$HERE/screens-shot.py" "$W/$1.png" 2>> "$W/shots.log"; }
screens() { kscreen-doctor "$@" >> "$W/screens.log" 2>&1; }
# The spike's program clicks only where it knows its own session, which has this name
ln -s wayland-uk "$XDG_RUNTIME_DIR/nested"
second=$(kscreen-doctor -o | sed 's/\x1b\[[0-9;]*m//g' | awk '/^Output/{n=$3} /Geometry: *1920,0/{print n}')
echo "the second screen is $second" >> "$W/screens.log"
step fullscreen && shot 1-fullscreen
[ -n "${CLICK:-}" ] && WAYLAND_DISPLAY=nested "$CLICK" 2400,540 >> "$W/screens.log" 2>&1
step windowed && shot 2-windowed
step unplug && screens "output.$second.disable"
step plug && shot 3-unplugged && screens "output.$second.enable" "output.$second.position.1920,0"
step back && shot 4-back
wait $app; echo "$?" > "$W/exit"
INSIDE
chmod +x "$W/inside.sh"
KWIN_ARGS="--output-count 3" KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 timeout 170 "$HERE/nested.sh" "$W/inside.sh" "$HERE" "$W" "$APP" \
  --data-dir "$W/data" --songs "$W/songs" --usdb-url http://127.0.0.1:9 --check "$W/check" --check-part displays --check-seconds 120 "$@" > "$W/session.log" 2>&1
echo "exit $(cat "$W/exit" 2>/dev/null || echo none)"
pgrep -f -- "--data-dir $W/data" > /dev/null && echo "still running" && exit 1
[ "$(cat "$W/exit" 2>/dev/null)" = 0 ]
