#!/bin/bash
# One song from Load to the scores in the real app, and once more with the keys of the game: an invisible session with a
# silent output, and a microphone that hears this output (the song is sung by a generated voice). Linux with
# PipeWire only. No real output and no real microphone is used: it runs on a sound server of its own (tools/own-sound.sh).
#   tools/song-check.sh <program> <work folder> [more arguments for the program]
# The work folder is emptied. Pictures of the screen are in it. Environment: SONGS (a folder instead of the
# made song), CHECK_PART, CLICK (a program that clicks at x,y in the session of $WAYLAND_DISPLAY: it closes the songbook's code), YOUTUBE (a file with yt-dlp's answer (-J) that is still valid, about six hours: then the song is this
# video, and YouTube is asked for nothing but its streams), TO_END (with YOUTUBE: the video is played to its end),
# CHECK_ALSO=pl (every picture also in Polish, as pl-<name>.png).
# LOOK=bright or dark (the made song has a plain video of this kind, for looking at what is drawn over it).
# COVER=1 (the made song has a cover: with NO_VIDEO it is the ground of the singing screen).
# NO_VIDEO (the made song without its video: the singing screen shows its ground, and no video is looked for).
# For soak-check.sh: PROGRAMS (a folder put first on PATH, with a yt-dlp of its own) and MORE_SECONDS (until it gives up).
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
[ -n "${UK_OWN_SOUND:-}" ] || exec "$HERE/../../../tools/own-sound.sh" "$0" "$@"
APP=$(realpath "$1") W=$2; shift 2
rm -rf "$W"; mkdir -p "$W/data/settings" "$W/check"; W=$(cd "$W" && pwd)
if [ -n "${YOUTUBE:-}" ]; then
  SONGS=$W/songs; mkdir -p "$SONGS/Nobody - On YouTube" "$W/bin"
  printf '#!/bin/sh\ncase "$*" in *--version*) echo 2026.12.01;; *) echo lookup >> "%s"; cat "%s";; esac\n' "$W/lookups.log" "$(realpath "$YOUTUBE")" > "$W/bin/yt-dlp"
  chmod +x "$W/bin/yt-dlp"; PATH=$W/bin:$PATH
  id=$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['id'])" "$YOUTUBE")
  { printf '#ARTIST:Nobody\n#TITLE:On YouTube%s\n#VIDEO:v=%s\n#BPM:150\n#GAP:2000\n' "${TO_END:+, to its end}" "$id"
    for line in $(seq 0 50); do
      for note in 0 8 16 24; do echo ": $((line * 40 + note)) 6 $((note / 4)) la"; done
      echo "- $((line * 40 + 32))"
    done
    echo ": 2040 6 0 la"; echo E; } > "$SONGS/Nobody - On YouTube/song.txt"
fi
[ -n "${SONGS:-}" ] || { SONGS=$W/songs; python3 "$HERE/song-check-song.py" "$SONGS/Nobody - Twenty seconds" ${LOOK:+--look "$LOOK"} ${COVER:+--cover}; }
if [ -n "${NO_VIDEO:-}" ]; then
  made="$SONGS/Nobody - Twenty seconds"; rm -f "$made/song.mp4"; sed -i '/^#VIDEO:/d' "$made/song.txt"
fi
[ -z "${PROGRAMS:-}" ] || PATH=$PROGRAMS:$PATH
more=$((${TO_END:+240} + ${MORE_SECONDS:-0}))
modules=()
trap 'for module in "${modules[@]}"; do pactl unload-module "$module"; done' EXIT
# On the server of its own nothing else plays, so the microphone hears only the song
modules+=("$(pactl load-module module-null-sink sink_name=uk_check rate=48000 channels=2)")
modules=("$(pactl load-module module-remap-source master=uk_check.monitor source_name=uk_check_mic source_properties=device.description=uk_check_mic)" "${modules[@]}")
# For the audio layer a microphone is one of ALSA's: the real ones and those with a name of their own
printf 'pcm.uk_check_mic {\n type pipewire\n playback_node "-1"\n capture_node "uk_check_mic"\n hint { show on description "uk_check_mic" }\n}\n' > "$W/alsa.conf"
out='{"mpvDeviceId":"pipewire/uk_check","deviceChannels":2,"channelOffset":0,"gain":0.8,"name":"uk_check"}'
echo "{\"game\":$out,\"preview\":$out,\"latencyMs\":{}}" > "$W/data/settings/outputs.json"
# In this house only, for some seconds, with an invented song
echo '{"port":18973,"pinEnabled":true,"pin":"1234","autoStart":false,"requestsClosed":false}' > "$W/data/settings/songbook.json"

if [[ ${CHECK_PART:-} = duo || ${CHECK_PART:-} = trio || ${CHECK_PART:-} = room || ${CHECK_PART:-} = floor || ${CHECK_PART:-} = eight ]]; then
  [[ $CHECK_PART != eight ]] || MICS=8
  source "$HERE/four-mics.sh"
  mkdir -p "$W/bin"
  printf '#!/bin/sh\ncase "$*" in *--version*) echo 2026.12.01+stand-in;; *) exit 1;; esac\n' > "$W/bin/yt-dlp"
  chmod +x "$W/bin/yt-dlp"
  export PATH="$W/bin:$PATH"
  [[ $(yt-dlp --version) == *+stand-in ]] || exit 1
fi
# CHECK_PART=floor uses four separate inputs. Only the first gets a generated voice.
if [[ ${CHECK_PART:-} = floor || ${CHECK_PART:-} = duo || ${CHECK_PART:-} = trio || ${CHECK_PART:-} = eight ]]; then
  python3 - "$W/songs/Nobody - Twenty seconds/song.txt" "$CHECK_PART" <<'DUET'
from pathlib import Path
import re
import sys
chart = Path(sys.argv[1])
headers, notes = chart.read_text().split(": ", 1)
notes = ": " + notes.removesuffix("E\n")
# Two singers have words of their own, four sing the same
second = re.sub(r"(?m)^([:*F] \S+ \S+ \S+ ).*$", r"\1oh ", notes) if sys.argv[2] in ("duo", "eight") else notes
names = ("Upper", "Lower") if sys.argv[2] == "eight" else ("Freddie Mercury", "David Bowie")
chart.write_text(headers + f"#P1:{names[0]}\n#P2:{names[1]}\nP1\n" + notes + "P2\n" + second + "E\n")
DUET
  echo '{"difficulty":"Medium"}' > "$W/data/settings/game-defaults.json"
  script=floor-phone; [ $CHECK_PART != eight ] || script=eight-phone
  python3 "$HERE/$script.py" "$W/check" "$CHECK_PART" > "$W/phone.log" 2>&1 &
  phone=$!
fi

cat > "$W/inside.sh" <<'INSIDE'
#!/bin/bash
# In the session: <here> <work folder> <program and its arguments>. A picture for every report "step-…"
HERE=$1 W=$2; shift 2
"$@" > "$W/app.log" 2>&1 & app=$!
# The program that clicks looks for a session of this name
ln -s wayland-uk "$XDG_RUNTIME_DIR/nested" 2>/dev/null
while kill -0 $app 2>/dev/null; do
  for step in "$W"/check/step-*.json; do
    name=$(basename "$step" .json)
    [ -e "$step" ] && [ ! -e "$W/$name.png" ] && python3 "$HERE/screens-shot.py" "$W/$name.png" 2>> "$W/shots.log" &&
      [ $name = step-3-songbook-code ] && [ -n "${CLICK:-}" ] && WAYLAND_DISPLAY=nested "$CLICK" 960,540 >> "$W/shots.log" 2>&1
  done
  sleep 0.1
done
wait $app; echo "$?" > "$W/exit"
INSIDE
chmod +x "$W/inside.sh"
ALSA_CONFIG_PATH=/usr/share/alsa/alsa.conf:$W/alsa.conf KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 \
  timeout $((more + 260)) "$HERE/nested.sh" "$W/inside.sh" "$HERE" "$W" "$APP" --data-dir "$W/data" --songs "$SONGS" --usdb-url http://127.0.0.1:9 \
  --check "$W/check" --check-part "${CHECK_PART:-song}${CHECK_ALSO:++$CHECK_ALSO}" --check-seconds $((more + 220)) --check-sound "$@" > "$W/session.log" 2>&1
[ -z "${YOUTUBE:-}" ] || echo "lookups: $(wc -l < "$W/lookups.log")"
if [ -n "${phone:-}" ]; then wait "$phone" || { cat "$W/phone.log"; exit 1; }; fi
echo "exit $(cat "$W/exit" 2>/dev/null || echo none)"
# What the window would show as a report to send, also when the steps went on
if grep -A3 "Fault in the page" "$W/app.log" "$W"/data/logs/*.log 2>/dev/null; then echo "A FAULT in the page"; echo 1 > "$W/exit"; fi
pgrep -f -- "--data-dir $W/data" > /dev/null && echo "still running" && exit 1
# How late the tones came (SOAK.md says what is normal)
[ ! -e "$W/check/check.json" ] || python3 -c '
import json, sys
h = json.load(open(sys.argv[1])).get("hearing")
if h: print("tones after the clock: median {medianMs:.0f}, highest {highestMs:.0f} ms, {notHeard} not heard; the microphone\x27s stream fell behind {slips}×, {slippedMs:.0f} ms".format(**h))' "$W/check/check.json"
# The page cannot see what lies below it: the made video has much magenta, and the app none. Under the singing screen's
# lane and the between-songs shade it is dimmed, so a dark magenta counts too (on 2026-12-19: 0 pixels without the
# video, over 6000 with it)
case ${CHECK_PART:-song} in
  song) steps="2-between 5-playing 7-nothing-over-it";;
  floor|duo|trio|eight) steps="lanes";;
  video-preview) steps="1-preview 2-again";;
  *) steps="";;
esac
if [ -e "$SONGS/Nobody - Twenty seconds" ] && [ -z "${NO_VIDEO:-}${LOOK:-}" ]; then
  for step in $steps; do
    ffmpeg -v error -i "$W/step-$step.png" -f rawvideo -pix_fmt rgb24 - | python3 -c '
import sys
data = sys.stdin.buffer.read()
pixels = zip(data[0::3], data[1::3], data[2::3])
if sys.argv[1] == "2-between":
    # The TV shades the picture with 70–95% navy. Look for the resulting dark magenta band.
    count = sum(55 < r < 95 and g < 27 and 60 < b < 105 and 2 < b-r < 18 and r > 3*g for r,g,b in pixels)
else:
    count = sum(r > 90 and g < 50 and b > 90 and abs(r - b) < 30 and r > 2 * g + 40 for r,g,b in pixels)
print(f"{sys.argv[1]}: {count} pixels of the video in the window")
sys.exit(count < 2000)' "$step" || { echo "NO VIDEO in $step"; echo 1 > "$W/exit"; }
  done
fi
# The made cover is orange, crimson and blue: its crimson is on the singing screen, and none in the app's own dark ground
if [ -n "${COVER:-}" ] && [ -n "${NO_VIDEO:-}" ] && [ "${CHECK_PART:-song}" = song ]; then
  for step in 5-playing 7-nothing-over-it; do
    ffmpeg -v error -i "$W/step-$step.png" -f rawvideo -pix_fmt rgb24 - | python3 -c '
import sys
data = sys.stdin.buffer.read()
count = sum(r > 40 and g < 30 and b > 20 and r > 1.25 * b for r, g, b in zip(data[0::3], data[1::3], data[2::3]))
print(f"{sys.argv[1]}: {count} pixels of the cover in the window")
sys.exit(count < 20000)' "$step" || { echo "NO COVER in $step"; echo 1 > "$W/exit"; }
  done
fi
if [ -n "${CLICK:-}" ]; then
  grep -q '"codeClosedByClick": *true' "$W/check/check.json" && echo "a click closes the songbook's code" || { echo "THE CLICK did not close the code"; echo 1 > "$W/exit"; }
fi
[ "$(cat "$W/exit" 2>/dev/null)" = 0 ] || exit 1

if [[ ${CHECK_PART:-} = floor ]]; then
  [[ $(cat "$W/exit") = 0 ]] || exit 1
  mkdir "$W/restart"
  python3 "$HERE/floor-phone.py" "$W/restart" restart-floor > "$W/phone-restart.log" 2>&1 &
  phone=$!
  ALSA_CONFIG_PATH=/usr/share/alsa/alsa.conf:$W/alsa.conf timeout 140 "$HERE/nested.sh" "$APP" \
    --data-dir "$W/data" --songs "$SONGS" --usdb-url http://127.0.0.1:9 --check "$W/restart" \
    --check-part restart-floor --check-seconds 125 --check-sound "$@" > "$W/restart.log" 2>&1 || { kill $phone; cat "$W/phone-restart.log" "$W/restart/check.json"; exit 1; }
  wait $phone || { cat "$W/phone-restart.log"; exit 1; }
fi
