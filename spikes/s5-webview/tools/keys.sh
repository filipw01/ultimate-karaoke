#!/usr/bin/env bash
# Runs inside tools/nested.sh: starts the app and presses keys once its page is ready.
# Usage: tools/nested.sh tools/keys.sh <scenario> <variant> <seconds> <out> <steps for keyinject...>
set -u
here=$(dirname "$(readlink -f "$0")")/..
scenario=$1 variant=$2 seconds=$3 out=$4
shift 4
mkdir -p "$out"
# IME=<engine>: IBus for GTK programs (GTK_IM_MODULE=ibus). With KWIN_ARGS="--inputmethod …/ibus-kwin.sh" KWin has
# already started IBus, and only the engine is chosen.
if [ -n "${IME:-}" ]; then
  if [ -z "${KWIN_ARGS:-}" ]; then
    export GTK_IM_MODULE=ibus
    ibus-daemon --xim --panel disable &
  fi
  for _ in $(seq 50); do ibus engine "$IME" >/dev/null 2>&1 && break; sleep 0.1; done
  echo "[ime] engine: $(ibus engine 2>&1)"
fi
"$here/src-tauri/target/release/s5-webview" --scenario "$scenario" --variant "$variant" --seconds "$seconds" --out "$out" \
  --limit $((seconds + 20)) 2>&1 | while IFS= read -r line; do
  echo "$line"
  case $line in *" READY") (sleep 0.4; "$here/keyinject/target/release/keyinject" "$@") & ;; esac
done
[ -z "${IME:-}" ] || ibus exit >/dev/null 2>&1 || true
