#!/usr/bin/env bash
# Acceptance items 1 and 2 of S2 as one run: a YouTube video in three windows with its sound on output B, while the
# preview plays an mp3 on output A. env: YT=<id> S=<seconds> MPV=<option=value,…>. Both outputs are virtual (nothing is heard) and are recorded at their monitors.
cd "$(dirname "$(readlink -f "$0")")/.."; media=$PWD/../../local/media; mkdir -p out; n=${1:-sound}
before=$(pactl get-default-sink); ids=()
trap 'kill $ra $rb 2>/dev/null; for i in "${ids[@]}"; do pactl unload-module "$i"; done; echo "default output before $before, after $(pactl get-default-sink)"' EXIT
for s in a b; do ids+=("$(pactl load-module module-null-sink sink_name=uk_s1_$s rate=48000 channels=2)"); done
parec --device=uk_s1_a.monitor --format=float32le --rate=48000 --channels=2 --raw > "out/$n-a.raw" & ra=$!
parec --device=uk_s1_b.monitor --format=float32le --rate=48000 --channels=2 --raw > "out/$n-b.raw" & rb=$!
PIPEWIRE_RUNTIME_DIR=$XDG_RUNTIME_DIR PULSE_SERVER=unix:$XDG_RUNTIME_DIR/pulse/native LIMIT=$((${S:-20} + 40)) bench/nested.sh 3 target/release/s1-video-layer \
  --layer subsurface --windows 3 --fullscreen-displays --media yt:${YT:-aqz-KE-bpKQ} --seconds ${S:-20} ${MPV:+--mpv $MPV} --volume 100 --audio-device ${AO:-pipewire}/uk_s1_b \
  --preview "$media/test_tone.mp3" --preview-device ${AO:-pipewire}/uk_s1_a --mpv-log --report "out/$n.json" > "out/$n.log" 2>&1
kill $ra $rb
python3 - "out/$n" <<'P'
import array, math, sys
for o in "ab":
    d = array.array("f"); b = open(f"{sys.argv[1]}-{o}.raw", "rb").read(); d.frombytes(b[:len(b) // 8 * 8])
    x = d[0::2]
    # One value per second, from the first second with sound.
    print(o.upper(), "seconds", len(x) // 48000, "left rms and its 330 Hz part per second:")
    for s in range(len(x) // 48000):
        y = x[s * 48000:(s + 1) * 48000]; r = math.sqrt(sum(v * v for v in y) / 48000)
        c = sum(v * math.cos(2 * math.pi * 330 * i / 48000) for i, v in enumerate(y)); q = sum(v * math.sin(2 * math.pi * 330 * i / 48000) for i, v in enumerate(y))
        print(f"{r:.4f}/{2 * math.hypot(c, q) / 48000:.4f}", end=" ")
    print()
P
rm -f "out/$n-a.raw" "out/$n-b.raw"
python3 bench/sum.py "out/$n.json"
grep -iE "ukyt|opened|requests|refused|lookup" "out/$n.log" | cut -c1-200 | head -20
