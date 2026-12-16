#!/usr/bin/env bash
# S5's canvas (1920×1080) for a minute over a playing 1080p video, on the integrated GPU, as S5 pinned it. Full-screen
# display window in a nested KWin. usage: igpu.sh <name> <app arguments…>   env: CPUS=0,1 for two processor cores
n=$1; shift
export DRI_PRIME=${IGPU:-pci-0000_0e_00_0}
echo "== $n $*  load before: $(cut -d' ' -f1-3 /proc/loadavg)"
LIMIT=110 ${CPUS:+taskset -c $CPUS} bench/nested.sh "${MONITORS:-1}" target/release/s1-video-layer --canvas game --fullscreen-displays --report "out/$n.json" "$@" > "out/$n.log" 2>&1 || tail -3 "out/$n.log"
python3 bench/sum.py "out/$n.json"
