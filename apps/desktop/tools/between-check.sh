#!/bin/bash
# The TV between songs in the real app (src/tv/check-between.ts): the music line, the rating columns, the singing sessions and
# the end of an evening. In an invisible session and on a sound server of its own; the sound is measured: silence while the
# music is off, and 6 to 8 dB below a song while it is on, with the volume at 20 % and at 100 %. Pictures in <work folder>/check.
#   tools/between-check.sh <program> <work folder, is emptied>
# AWAKE=<minutes>: instead, one song and then nobody does anything for so long, with the app on the desktop's own session bus,
# and what KDE's PowerDevil holds is written down every 10 s (awake.log). It asks for nothing but what the app asks.
# START=1: instead, the start screen with four microphones and four singers: nothing may lie over anything else.
# NAMES=new: instead, a start with four names of tonight and no open session: one is removed, then the evening is ended.
# NAMES=old: the same names in a file without a time, as the app wrote it before, after an evening of yesterday: they are gone.
# CHECK_ALSO=pl: every picture also in Polish.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
[ -n "${UK_OWN_SOUND:-}" ] || exec "$HERE/../../../tools/own-sound.sh" "$0" "$@"
APP=$(realpath "$1") W=$2; shift 2
rm -rf "$W"; mkdir -p "$W/data/settings" "$W/check" "$W/bin"; W=$(cd "$W" && pwd)
python3 "$HERE/between-songs.py" "$W" || exit 1
printf '#!/bin/sh\ncase "$*" in *--version*) echo 2026.12.01+stand-in;; *) exit 1;; esac\n' > "$W/bin/yt-dlp"
chmod +x "$W/bin/yt-dlp"; export PATH="$W/bin:$PATH"
pactl load-module module-null-sink sink_name=uk_check rate=48000 channels=2 > /dev/null || exit 1
pactl load-module module-remap-source master=uk_check.monitor source_name=uk_check_mic source_properties=device.description=uk_check_mic > /dev/null || exit 1
printf 'pcm.uk_check_mic {\n type pipewire\n playback_node "-1"\n capture_node "uk_check_mic"\n hint { show on description "uk_check_mic" }\n}\n' > "$W/alsa.conf"
out='{"mpvDeviceId":"pipewire/uk_check","deviceChannels":2,"channelOffset":0,"gain":0.8,"name":"uk_check"}'
echo "{\"game\":$out,\"preview\":$out,\"latencyMs\":{}}" > "$W/data/settings/outputs.json"
echo '{"port":18975,"pinEnabled":true,"pin":"1234","autoStart":true,"requestsClosed":false}' > "$W/data/settings/songbook.json"
if [ -n "${START:-}" ]; then
  modules=()
  source "$HERE/four-mics.sh"
  sed -i 's/"active": false/"active": true/g' "$W/data/settings/players.json"
  echo '{"port":18975,"pinEnabled":false,"autoStart":true,"requestsClosed":false}' > "$W/data/settings/songbook.json"
  for name in Kasia Maksymilian "Ola i Tomek" "Wujek Zbyszek"; do
    until curl -fsS --max-time 2 -H 'Content-Type: application/json' -d "{\"action\":\"add\",\"name\":\"$name\"}" http://127.0.0.1:18975/api/singers; do sleep 1; done
  done > "$W/singers.log" 2>&1 & singers=$!
fi
if [ -n "${NAMES:-}" ]; then
  python3 - "$W/data/settings/party.json" "$NAMES" <<'PARTY'
import json, sys
from datetime import datetime, timezone
names = ["Kasia", "Maksymilian", "Ola i Tomek", "Wujek Zbyszek"]
sung = [{"who": {"name": name}, "voice": None} for name in names]
tonight = {"changedAt": datetime.now(timezone.utc).isoformat()} if sys.argv[2] == "new" else {}
json.dump({**tonight, "queue": [], "requests": [], "newSongsFor": [], "holders": [[mic, {"name": name}] for mic, name in enumerate(names, 1)],
           "evening": {"singers": [{"name": name, "clientId": f"phone{mic}"} for mic, name in enumerate(names, 1)],
                       "lastSung": sung, "lastDuet": [{**one, "voice": n % 2} for n, one in enumerate(sung)]}}, open(sys.argv[1], "w"))
PARTY
fi
part=${START:+start}${NAMES:+names}; [ "${NAMES:-}" = old ] && part=oldnames; part=${part:-between}; seconds=300; program=("$APP") recorder= watcher=
if [ -n "${AWAKE:-}" ]; then
  part=awake-$AWAKE seconds=$((AWAKE * 60 + 120))
  program=(env "DBUS_SESSION_BUS_ADDRESS=${DBUS_SESSION_BUS_ADDRESS:?}" "$APP")
  while :; do
    echo "$(date +%s) $(busctl --user call org.kde.Solid.PowerManagement.PolicyAgent /org/kde/Solid/PowerManagement/PolicyAgent \
      org.kde.Solid.PowerManagement.PolicyAgent ListInhibitions 2>&1)"; sleep 10
  done > "$W/awake.log" & watcher=$!
else
  date +%s.%N > "$W/recorded-from"
  parec --device=uk_check.monitor --format=s16le --rate=48000 --channels=1 --latency-msec=50 > "$W/sound.raw" & recorder=$!
fi
trap 'kill $recorder $watcher ${singers:-} 2>/dev/null' EXIT
WIDTH=1920 HEIGHT=1080 ALSA_CONFIG_PATH=/usr/share/alsa/alsa.conf:$W/alsa.conf timeout $((seconds + 40)) "$HERE/nested.sh" "${program[@]}" \
  --data-dir "$W/data" --engine-folder /nowhere --usdb-url http://127.0.0.1:9 --check "$W/check" --check-sound \
  --check-part "$part${CHECK_ALSO:++$CHECK_ALSO}" --check-seconds "$seconds" "$@" > "$W/app.log" 2>&1
code=$?
cat "$W/check/check.json"
echo "the app: $code"
if [ -n "${AWAKE:-}" ]; then
  awk '/Ultimate Karaoke/ {held++; next} {free++} END {print held+0 " looks with the request held, " free+0 " without"}' "$W/awake.log"
  exit $code
fi
[ -n "${START:-}${NAMES:-}" ] && exit $code
kill $recorder; wait $recorder 2>/dev/null
python3 - "$W" <<'MEASURE' || code=1
import array, json, math, sys
from pathlib import Path
work = Path(sys.argv[1])
began, sound = float((work / "recorded-from").read_text()), array.array("h")
raw = (work / "sound.raw").read_bytes(); sound.frombytes(raw[:len(raw) // 2 * 2])
marks = json.loads((work / "check/check.json").read_text()).get("marks", {})
def db(name):
    first = int((marks[name] - began + 0.3) * 48000)
    part = sound[first:first + int(1.5 * 48000)]
    return 20 * math.log10(max(math.sqrt(sum(s * s for s in part) / max(len(part), 1)), 0.01) / 32768)
try:
    levels = {name: db(name) for name in ("off", "music 20", "music 100", "song 20", "song 100", "after")}
except KeyError as gone:
    sys.exit(f"not measured: {gone}")
print("dB full scale:", {name: round(level, 1) for name, level in levels.items()})
wrong = [] if levels["off"] < -70 else ["sound while the music is off"]
below = {name: levels[f"song {name.split()[-1]}" if " " in name else "song 100"] - levels[name] for name in ("music 20", "music 100", "after")}
print("dB below the song:", {name: round(level, 1) for name, level in below.items()})
wrong += [f"{name}: {level:.1f} dB below the song, not 6 to 8" for name, level in below.items() if not 6 <= level <= 8]
print("\n".join(wrong) or "the music is 6 to 8 dB below the songs, at both volumes, before and after a song"); sys.exit(bool(wrong))
MEASURE
exit $code
