#!/usr/bin/env bash
# One measured run on the real desktop, once the machine is calm. usage: run.sh <name> <app arguments…>
n=$1; shift
for _ in $(seq ${CALM_TRIES:-50}); do
  read -r a _ < <(vmstat 1 3 | tail -1 | awk '{print 100-$15}'); [ "$a" -lt 12 ] && break; sleep 2
done
timeout 60 target/release/s1-video-layer --seconds 8 --display-width 1130 --display-height 635 --report out/$n.json "$@" > out/$n.log 2>&1 || tail -3 out/$n.log
echo "machine busy before the run: $a %"; python3 bench/sum.py out/$n.json
