#!/bin/bash
# Build the one-file installer from a checkout.
set -euo pipefail
cd "$(dirname "$0")/../.."
[[ $(uname -sm) == 'Darwin arm64' ]] || { echo "Requires an Apple Silicon Mac." >&2; exit 1; }
if [[ -z ${HEAVY_HELD:-} ]]; then
  exec tools/heavy.sh tools/mac/build.sh
fi
(cd packages && npm ci --no-audit --no-fund)
(cd apps/desktop && npm ci --no-audit --no-fund && npm run build)
cargo build --release --locked --features tauri/custom-protocol -j "${CARGO_BUILD_JOBS:-4}" \
  --manifest-path apps/desktop/src-tauri/Cargo.toml
tools/mac/package.sh
echo "Ready: $PWD/local/Install-Ultimate-Karaoke.command"
