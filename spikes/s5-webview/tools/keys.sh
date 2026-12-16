#!/usr/bin/env bash
# Runs inside tools/nested.sh: starts the app and presses keys once its page is ready.
# Usage: tools/nested.sh tools/keys.sh <scenario> <variant> <seconds> <out> <steps for keyinject...>
set -u
here=$(dirname "$(readlink -f "$0")")/..
scenario=$1 variant=$2 seconds=$3 out=$4
shift 4
mkdir -p "$out"
"$here/src-tauri/target/release/s5-webview" --scenario "$scenario" --variant "$variant" --seconds "$seconds" --out "$out" \
  --limit $((seconds + 20)) 2>&1 | while IFS= read -r line; do
  echo "$line"
  case $line in *" READY") (sleep 0.4; "$here/keyinject/target/release/keyinject" "$@") & ;; esac
done
