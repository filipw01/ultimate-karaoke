#!/usr/bin/env bash
# Inside nested.sh: run the app, take a screenshot, click, take another. usage: look.sh <name> "<x,y x,y…>" <app arguments…>
name=$1 clicks=$2; shift 2
target/release/s1-video-layer "$@" --report out/$name.json 2> >(grep -v radv >&2) & app=$!
sleep ${BEFORE:-5}
python3 bench/shot.py out/$name-1.png
if [ -n "$clicks" ]; then
  target/release/kwin-click $clicks
fi
sleep 0.4
python3 bench/shot.py out/$name-2.png
[ -n "${PROBE:-}" ] && python3 bench/shot.py --probe "$PROBE"
wait $app
