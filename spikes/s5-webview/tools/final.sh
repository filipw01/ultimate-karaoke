#!/usr/bin/env bash
# The last pass: warnings of Solid's development build, then the numbers on a quiet machine. Run it through the lock.
set -u
cd "$(dirname "$(readlink -f "$0")")/.."
export CARGO_HOME=$PWD/local/cargo-home CARGO_NET_OFFLINE=true npm_config_cache=${TMPDIR:-/tmp}/npm
build() { npm run build 2>&1 | grep -iE 'error|kB' ; (cd src-tauri && touch build.rs && cargo build --release -j 6 2>&1 | grep -A14 -E '^(error|warning)'); }
echo "## development build: warnings"
SOLID_DEV=1 build
tools/measure.sh nested default local/dev table:recycled:2 table:repeat:2 canvas:direct:3 bridge::1
tools/nested.sh "$PWD/tools/keys.sh" keys dev 6 "$PWD/local/dev" click:600,200 tap:57,3,50,150 "click:500,30" "type:30 48" 2>&1 | grep -E 'page|report'
echo "## production build"
build
free -m | sed -n 2p
tools/measure.sh desktop default local/desktop-quiet canvas:direct:60 table:recycled:6
S5_FEATURES=PreferPageRenderingUpdatesNear60FPS=0 tools/measure.sh desktop default local/desktop-120hz canvas:direct:15
tools/measure.sh nested igpu local/quiet-igpu canvas:direct:60 table:recycled:6 bridge::4
CPUS=0,1 tools/measure.sh nested igpu local/quiet-igpu-2cores canvas:direct:60 table:recycled:6
WEBKIT_DISABLE_DMABUF_RENDERER=1 tools/measure.sh nested default local/no-dmabuf canvas:direct:15 table:recycled:4
WEBKIT_SKIA_ENABLE_CPU_RENDERING=1 tools/measure.sh nested default local/cpu-skia canvas:direct:15 table:recycled:4
python3 tools/summarize.py local/desktop-quiet local/desktop-120hz local/quiet-igpu local/quiet-igpu-2cores local/no-dmabuf local/cpu-skia
