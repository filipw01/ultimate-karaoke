#!/usr/bin/env bash
# Does a real sound output change the pace of the frames? 60 frames a second, three windows, nested. usage: pace.sh <name> <device|null> <media> [app arguments…]
cd "$(dirname "$(readlink -f "$0")")/.."; n=$1 d=$2 m=$3; shift 3; before=$(pactl get-default-sink)
id=$(pactl load-module module-null-sink sink_name=uk_s1_p rate=48000 channels=2); trap 'pactl unload-module $id' EXIT
[ "$d" = null ] && a=() || a=(--audio-device "$d/uk_s1_p" --volume 100)
echo "== $n $d $*  busy before: $(vmstat 1 4 | tail -1 | awk '{print 100-$15}') %"
PIPEWIRE_RUNTIME_DIR=$XDG_RUNTIME_DIR PULSE_SERVER=unix:$XDG_RUNTIME_DIR/pulse/native LIMIT=40 bench/nested.sh 3 target/release/s1-video-layer --layer subsurface --windows 3 \
  --fullscreen-displays --media "$m" --seconds "${S:-12}" "${a[@]}" --report "out/$n.json" "$@" > "out/$n.log" 2>&1
python3 bench/sum.py "out/$n.json" | cut -c1-330
