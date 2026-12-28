#!/usr/bin/env bash
# Builds, lints, tests, and runs the lab with each line of arguments at the same time. Run it from the repository:
#   HEAVY_MEM=6G tools/heavy.sh tools/own-sound.sh spikes/phone-mic/check.sh "--phones 2 --seconds 20" "--way post --seconds 20"
set -euo pipefail
cd "$(dirname "$0")"
cargo fmt
cargo clippy --release --all-targets -j 6 -q
cargo build --release -j 6 -q
cargo test --release -j 6 -q
mkdir -p local/out
target/release/phone-mic sim
rm -f local/out/*.txt
n=0
for arguments in "$@"; do
  n=$((n + 1))
  # shellcheck disable=SC2086
  target/release/phone-mic lab $arguments > "local/out/$n.txt" 2>&1 &
done
wait
cat local/out/*.txt 2>/dev/null || true
