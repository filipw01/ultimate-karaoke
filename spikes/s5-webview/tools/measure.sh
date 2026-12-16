#!/usr/bin/env bash
# Every measurement of RESULT.md that needs no hands. tools/measure.sh <nested|desktop> <gpu: default|igpu> <out> [scenario:variant:seconds …]
# `desktop` opens 1920×1080 windows on the real screen; each closes by itself.
set -u
here=$(dirname "$(readlink -f "$0")")/..
where=$1 gpu=$2 out=$(mkdir -p "$3" && readlink -f "$3")
shift 3
[ $# -gt 0 ] || set -- table:recycled:10 table:repeat:10 canvas:direct:60 canvas:cached:60 canvas:direct-clock:60 bridge::10
[ "$gpu" = igpu ] && export DRI_PRIME=${IGPU:-pci-0000_0e_00_0}
run=()
[ "$where" = nested ] && run=("$here/tools/nested.sh")
for job in "$@"; do
  IFS=: read -r scenario variant seconds <<<"$job"
  echo "== $scenario $variant ${seconds}s  load before: $(cut -d' ' -f1-3 /proc/loadavg)"
  ${CPUS:+taskset -c $CPUS} "${run[@]}" "$here/src-tauri/target/release/s5-webview" --scenario "$scenario" --variant "$variant" \
    --seconds "$seconds" --out "$out" --limit 200 2>&1 | grep -E 'report|watchdog|ERROR|REJECTED|panic|page'
done
