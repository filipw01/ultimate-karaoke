#!/bin/bash
# MICS=8: as many inputs; the app gets the first four, the others are added in it.
# Source after setting W, creating the first input and registering the module cleanup trap.
[ -n "${UK_OWN_SOUND:-}" ] || exit 1
for i in $(seq 2 ${MICS:-4}); do
  modules+=("$(pactl load-module module-null-sink sink_name=uk_check$i rate=48000 channels=2)")
  modules=("$(pactl load-module module-remap-source master=uk_check$i.monitor source_name=uk_check_mic$i)" "${modules[@]}")
  sed "s/uk_check_mic/uk_check_mic$i/g" "$W/alsa.conf" > "$W/mic$i.conf"
done
cat "$W"/mic*.conf >> "$W/alsa.conf"
python3 - > "$W/data/settings/players.json" <<'PYTHON'
import json
print(json.dumps({"players": [
    dict(id=i, active=i <= 2, micName=name, color=color, mixMuted=True,
         mic=dict(deviceId="uk_check_mic" + (str(i) if i > 1 else ""), channel="Mono"))
    for i, (name, color) in enumerate(zip(["Blue", "Red", "Green", "Gold"], ["blue", "red", "green", "yellow"]), 1)
]}))
PYTHON
ffmpeg -loglevel error -f lavfi -i sine=frequency=220:duration=2 -ar 48000 "$W/voice.wav" || exit 1
