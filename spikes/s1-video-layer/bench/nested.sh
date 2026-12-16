#!/usr/bin/env bash
# Runs a command inside an invisible KWin of its own (virtual monitors). Nothing appears on the real desktop.
# usage: nested.sh <monitors> <command…>   env: W, H, SCALE, X11=1
#
# Isolation matters: the runtime folder is private and the D-Bus can start no services. With the real
# XDG_RUNTIME_DIR a second xdg-document-portal starts and unmounts the desktop's /run/user/<uid>/doc.
set -u
n=$1; shift
run=$(mktemp -d /tmp/s1-nested.XXXXXX); chmod 700 "$run"
cat > "$run/bus.conf" <<C
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:dir=$run</listen><auth>EXTERNAL</auth>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
C
{
  echo '#!/usr/bin/env bash'
  echo 'export WAYLAND_DISPLAY=nested QT_QPA_PLATFORM=wayland S1_COMPOSITOR_PID=$PPID'
  [ "${X11:-0}" = 1 ] && echo 'export GDK_BACKEND=x11' || echo 'export GDK_BACKEND=wayland'
  # The compositor leaves only with its session, so the session always ends.
  printf 'timeout -k 2 %q ' "${LIMIT:-60}"; printf '%q ' "$@"; echo
} > "$run/inner.sh"
chmod +x "$run/inner.sh"
env -u DISPLAY -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS XDG_RUNTIME_DIR="$run" GTK_USE_PORTAL=0 NO_AT_BRIDGE=1 GIO_USE_VFS=local \
  KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 \
  timeout -k 3 $(( ${LIMIT:-60} + 10 )) dbus-run-session --config-file="$run/bus.conf" -- \
  kwin_wayland --virtual --no-lockscreen --no-global-shortcuts --no-kactivities --output-count "$n" \
  --width "${W:-1920}" --height "${H:-1080}" --scale "${SCALE:-1}" --socket nested --xwayland --exit-with-session "$run/inner.sh"
rc=$?
rm -rf "$run"
exit $rc
