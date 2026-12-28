#!/usr/bin/env bash
# Builds, lints and tests. From the repository: tools/heavy.sh spikes/phone-mic/check.sh
set -euo pipefail
cd "$(dirname "$0")"
cargo fmt
cargo clippy --release --all-targets -j 6 -q
cargo build --release -j 6 -q
cargo test --release -j 6 -q
target/release/phone-mic sim
