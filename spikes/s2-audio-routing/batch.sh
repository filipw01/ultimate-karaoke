#!/usr/bin/env bash
# Build both spikes and take every long measurement in one go (call it under the shared lock).
cd "$(dirname "$(readlink -f "$0")")"; export CARGO_HOME=$PWD/../s1-video-layer/target/cargo-home
cargo build --release -j 6 2>&1 | grep -E "^(error|warning)|^  *-->|Finished" ; (cd ../s1-video-layer && cargo build --release -j 6 2>&1 | grep -E "^(error|warning)|^  *-->|Finished")
[ "${1:-}" = build ] && exit
echo "load $(cat /proc/loadavg)"
target/release/s2-audio-routing accept --drift "${DRIFT:-180}" > out/accept.txt 2> out/accept.log; cat out/accept.txt
cd ../s1-video-layer; V=$PWD/../../local/media/test_1080p30.mp4; V6=$PWD/../../local/media/test_1080p60.mp4
bench/igpu.sh g-none --labels display1 --layer none --seconds 60
bench/igpu.sh g-30 --labels display1 --layer subsurface --seconds 60 --media "$V"
CPUS=0,1 bench/igpu.sh g-30-2c --labels display1 --layer subsurface --seconds 60 --media "$V"
bench/igpu.sh g-60 --labels display1 --layer subsurface --seconds 60 --media "$V6"
MONITORS=3 bench/igpu.sh g-3w --layer subsurface --seconds 60 --media "$V"
