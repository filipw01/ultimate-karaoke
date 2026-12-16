#!/usr/bin/env bash
# The real engine: builds, tests, then one song from the queue to its chart. Run it through the shared lock.
set -u
# With `interrupt` as the third argument: only the stop in the middle of a separation.
cd "$(dirname "$(readlink -f "$0")")"
export CARGO_HOME=$PWD/../s5-webview/local/cargo-home CARGO_NET_OFFLINE=true S6_MEMORY=${S6_MEMORY:-7G}
cargo test -j 6 -- --nocapture 2>&1 | grep -E '^(test |error|warning: unused|share|skipped)' -A3
cargo build --release -j 6 2>&1 | grep -E '^error' -A8
app=target/release/s6-engine
if [ "${3:-}" = interrupt ]; then exec $app interrupt "$1" "$2"; fi
free -m | sed -n 2,3p
echo "# first start of the app, which then ends without stopping its engine"; $app ensure
echo "# second start"; $app ensure
echo "# status"; $app status
echo "# another app version"; S6_VERSION=9.9 $app ensure
echo "# a song"; $app run "$1" "$2"
echo "# afterwards"; $app status
