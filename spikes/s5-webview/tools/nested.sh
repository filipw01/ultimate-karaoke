#!/usr/bin/env bash
# Runs a command inside a headless KWin of its own: own runtime folder, own settings, own D-Bus session. Nothing
# shows on the desktop and no key press can reach it. Usage: tools/nested.sh <command...>
# WIDTH, HEIGHT: size of the virtual screen. XWAYLAND=1 starts Xwayland too.
set -euo pipefail
dir=$(mktemp -d "${TMPDIR:-/tmp}/s5-nested.XXXXXX")
chmod 700 "$dir"
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir"/{run,config,cache,data}
chmod 700 "$dir/run"
# XKB_LAYOUT, XKB_VARIANT: keyboard layout of the nested session
if [ -n "${XKB_LAYOUT:-}" ]; then
  printf '[Layout]\nUse=true\nLayoutList=%s\nVariantList=%s\n' "$XKB_LAYOUT" "${XKB_VARIANT:-}" > "$dir/config/kxkbrc"
fi
env -u DISPLAY -u WAYLAND_DISPLAY -u XMODIFIERS -u GTK_IM_MODULE -u QT_IM_MODULE \
  XDG_RUNTIME_DIR="$dir/run" XDG_CONFIG_HOME="$dir/config" XDG_CACHE_HOME="$dir/cache" XDG_DATA_HOME="$dir/data" \
  KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 QT_LOGGING_RULES="*=false" GSETTINGS_BACKEND=memory GTK_USE_PORTAL=0 NO_AT_BRIDGE=1 \
  dbus-run-session --config-file="$(dirname "$(readlink -f "$0")")/dbus-empty.conf" -- kwin_wayland --virtual --width "${WIDTH:-1920}" --height "${HEIGHT:-1080}" \
  --socket wayland-s5 --no-lockscreen --no-global-shortcuts ${XWAYLAND:+--xwayland} ${KWIN_ARGS:-} \
  --exit-with-session "$(printf '%q ' "$@")"
