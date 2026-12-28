#!/bin/bash
# `mic_load` with made-up microphones (tones) on a sound server of its own: four, eight, and eight on four dongles.
# Under tools/heavy.sh, after `cargo build --release -p uk-app --example mic_load`:
#   crates/uk-app/examples/mic_load.sh <seconds each> [a second round: 2]
cd "$(dirname "$0")/../../.." || exit 1
[ -n "${UK_OWN_SOUND:-}" ] || exec tools/own-sound.sh "$PWD/crates/uk-app/examples/mic_load.sh" "$@"
w=$(mktemp -d); trap 'kill $(jobs -p) 2>/dev/null; rm -rf $w' EXIT
pactl load-module module-null-sink sink_name=uk_out rate=48000 channels=2 >/dev/null; pactl set-default-sink uk_out
hz=(110 131 147 165 196 220 262 294)
for i in 1 2 3 4 5 6 7 8; do
  pactl load-module module-null-sink sink_name=uk_l$i rate=48000 channels=2 >/dev/null
  pactl load-module module-remap-source master=uk_l$i.monitor source_name=uk_load$i >/dev/null
  printf 'pcm.uk_load%d {\n type pipewire\n playback_node "-1"\n capture_node "uk_load%d"\n hint { show on description "uk_load%d" }\n}\n' $i $i $i >> $w/alsa.conf
  a=${hz[$((i-1))]}; b=${hz[$(((i+3)%8))]}
  # Left its own tone, right the one of four further: a dongle with two
  ffmpeg -loglevel error -f lavfi -i "aevalsrc='0.2*sin(2*PI*$a*t)+0.1*sin(4*PI*$a*t)|0.2*sin(2*PI*$b*t)+0.1*sin(4*PI*$b*t)':s=48000:d=120" $w/$i.wav
  paplay --device=uk_l$i $w/$i.wav &
done
sleep 1
export ALSA_CONFIG_PATH=/usr/share/alsa/alsa.conf:$w/alsa.conf
bin=crates/target/release/examples/mic_load
one=(); two=()
for i in 1 2 3 4 5 6 7 8; do one+=("uk_load$i:L@${hz[$((i-1))]}"); done
for i in 1 2 3 4; do two+=("uk_load$i:L@${hz[$((i-1))]}" "uk_load$i:R@${hz[$((i+3))]}"); done
for round in 1 ${2:-}; do
  $bin $1 "${one[@]:0:4}"; $bin $1 "${one[@]}"; $bin $1 "${two[@]}"
done
