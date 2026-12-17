#!/usr/bin/env bash
# Inside the container: a system bus, a session bus, GNOME Shell with virtual monitors, then the app.
n=$1; shift
if [ -z "${IN_SESSION:-}" ]; then
  mkdir -p /run/dbus /tmp/rt && chmod 700 /tmp/rt; rm -f /usr/share/dbus-1/system-services/org.freedesktop.login1.service; dbus-daemon --system --fork 2>/dev/null
  python3 -m dbusmock --system --template logind >/dev/null 2>&1 & sleep 1.5
  IN_SESSION=1 XDG_RUNTIME_DIR=/tmp/rt HOME=/tmp exec dbus-run-session -- "$0" "$n" "$@"
fi
m=(); for _ in $(seq "$MONITORS"); do m+=(--virtual-monitor 1920x1080@60); done
dbus-update-activation-environment XDG_RUNTIME_DIR HOME
env -u WAYLAND_DEBUG gnome-shell --headless --wayland-display nested "${m[@]}" > "out/$n-shell.log" 2>&1 & shell=$!
for _ in $(seq 100); do [ -S /tmp/rt/nested ] && break; sleep 0.1; done; sleep 3
[ -n "${SCALE:-}" ] && { gdctl set --logical-monitor --primary --monitor Meta-0 --scale "$SCALE"; gdctl show | grep -i "scale" | head -3; sleep 1; }
export WAYLAND_DISPLAY=nested S1_COMPOSITOR_PID=$shell; [ "$X11" = 1 ] && export GDK_BACKEND=x11 DISPLAY=:0 XAUTHORITY=$(ls -a /tmp/rt/.mutter-Xwaylandauth* | head -1) || export GDK_BACKEND=wayland
[ -n "$WAYLAND_DEBUG" ] || unset WAYLAND_DEBUG
timeout "$LIMIT" target/release/s1-video-layer "$@" --report "out/$n.json" > "out/$n.log" 2>&1 & app=$!
sleep "$SHOT_AT"; python3 gnome/look.py "out/$n" $CLICKS
wait $app; echo "app exit $?"; kill $shell; wait $shell 2>/dev/null
python3 bench/sum.py "out/$n.json"
