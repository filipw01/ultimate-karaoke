#!/usr/bin/env bash
# Runs the lab once for each argument, all at the same time, and keeps what each says in local/out/. After check.sh:
#   HEAVY_NORMAL_PRIORITY=1 tools/heavy.sh tools/own-sound.sh spikes/phone-mic/measure.sh "--phones 4" "--phones 8 --way post"
set -uo pipefail
cd "$(dirname "$0")"
mkdir -p local/out
rm -f local/out/*.txt
n=0
for arguments in "$@"; do
  n=$((n + 1))
  # shellcheck disable=SC2086
  target/release/phone-mic lab $arguments > "local/out/$n.txt" 2>&1 &
done
wait
python3 summary.py local/out/*.txt
