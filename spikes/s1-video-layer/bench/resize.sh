#!/usr/bin/env bash
# Inside nested.sh: resize, maximize, fullscreen, hide and show, with captures keyed to the app's own step messages.
# usage: resize.sh <name> <app arguments…>
name=$1; shift; log=out/$name-steps.txt; : > "$log"
target/release/s1-video-layer "$@" --resize --report out/$name.json 2> >(grep --line-buffered -v radv >> "$log") & app=$!
at() { until grep -q "step: $1$" "$log"; do sleep 0.05; kill -0 $app 2>/dev/null || { echo "app gone before $1"; exit 1; }; done; sleep "$2"; }
at resize 0.1;     python3 bench/gaps.py 5 out/$name-worst
at maximize 1.2;   python3 bench/shot.py out/$name-max.png
at fullscreen 1.2; python3 bench/shot.py out/$name-full.png
at hide 0.3;       python3 bench/shot.py out/$name-hidden.png
at show 1;         python3 bench/shot.py out/$name-shown.png
wait $app; echo "app exit $?"
grep -vE "step:|loaded|GLArea" "$log"
