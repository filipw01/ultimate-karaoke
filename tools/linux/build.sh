#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
[[ $(uname -sm) == 'Linux x86_64' ]] || exit 1
if [[ -z ${HEAVY_HELD:-} ]]; then exec tools/heavy.sh tools/linux/build.sh "$@"; fi
tag=${1:?Pass the release tag}
version=$(jq -r .version apps/desktop/src-tauri/tauri.conf.json)
[[ $tag == "v$version" || $tag == "v$version-"* ]] && [[ $tag =~ ^v[0-9A-Za-z.-]+$ ]] || exit 2
(cd packages && npm ci --no-audit --no-fund)
(cd apps/desktop && npm ci --no-audit --no-fund && npm run build)
cargo build --release --locked --features tauri/custom-protocol -j "${CARGO_BUILD_JOBS:-4}" \
  --manifest-path apps/desktop/src-tauri/Cargo.toml
tools/linux/package.sh "$tag"
