#!/bin/bash
# Under tools/heavy.sh, pass a release binary and a new folder for the private session.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
[ -n "${UK_OWN_SOUND:-}" ] || exec "$root/tools/own-sound.sh" "$0" "$@"
app=$(realpath "$1")
mkdir "$2"
work=$(realpath "$2")
mkdir -p "$work/data/settings" "$work/data/creator" "$work/made"
python3 - "$work" <<'PYTHON'
import json, sys
from pathlib import Path
root = Path(sys.argv[1])
(root / "data/creator/song-output.json").write_text(json.dumps({"folder": str(root / "made"), "video_height": 720, "audio_format": "mp3"}))
PYTHON
"$here/evening-songs.py" "$work/songs" --sofa
echo '{"port":18976,"autoStart":false,"pinEnabled":false}' > "$work/data/settings/songbook.json"
W=$work
modules=()
trap 'for module in "${modules[@]}"; do pactl unload-module "$module" || true; done' EXIT
modules+=("$(pactl load-module module-null-sink sink_name=uk_check rate=48000 channels=2)")
modules=("$(pactl load-module module-remap-source master=uk_check.monitor source_name=uk_check_mic source_properties=device.description=uk_check_mic)" "${modules[@]}")
# For the audio layer a microphone is one of ALSA's: the real ones and those with a name of their own
printf 'pcm.uk_check_mic {\n type pipewire\n playback_node "-1"\n capture_node "uk_check_mic"\n hint { show on description "uk_check_mic" }\n}\n' > "$W/alsa.conf"
source "$here/four-mics.sh"
export ALSA_CONFIG_PATH=/usr/share/alsa/alsa.conf:$work/alsa.conf
export SOFA_VOICE_COMMAND="bash '$here/sofa-voice.sh' '$work/voice.wav'"
# Keep the application's output separate from all four microphone signals.
pactl load-module module-null-sink sink_name=uk_room rate=48000 channels=2 >/dev/null
out='{"mpvDeviceId":"pipewire/uk_room","deviceChannels":2,"channelOffset":0,"gain":0,"name":"uk_room"}'
echo "{\"game\":$out,\"preview\":$out,\"latencyMs\":{}}" > "$work/data/settings/outputs.json"
mkdir "$work/bin"
printf '#!/bin/sh\ncase "$*" in *--version*) echo 2026.12.01+stand-in;; *) exit 1;; esac\n' > "$work/bin/yt-dlp"
chmod +x "$work/bin/yt-dlp"
export PATH="$work/bin:$PATH" UK_FAKE_AUDIO="$work/voice.wav"
unset UK_FAKE_SETUP
[[ $(yt-dlp --version) == *+stand-in ]] || exit 1
base=http://127.0.0.1:18976
timeout 250 "$here/nested.sh" "$app" --data-dir "$work/data" --songs "$work/songs" --engine-folder "$here/fake-engine" --engine-python "$root/.venv/bin/python" \
  --usdb-url http://127.0.0.1:9 --check "$work/check" --check-part sofa --check-sound --check-seconds 230 > "$work/app.log" 2>&1 &
session=$!
for _ in {1..450}; do
  [ -f "$work/check/ready.json" ] && break
  kill -0 "$session" || { tail "$work/app.log"; exit 1; }
  sleep .1
done
[ -f "$work/check/ready.json" ] || { tail "$work/app.log"; wait "$session"; exit 1; }
result=0
if [ "${3:-}" = evening ]; then
  # evening.py exercises one browser locale per session. Set and verify it before its first phone action.
  timeout 170 python3 - "$root/crates/uk-songbook/tools/evening.py" "$base" "${4:-en}" <<'EVENING' || result=$?
import runpy, sys
from pathlib import Path

sys.dont_write_bytecode = True
_, script, base, language = sys.argv
sys.path.insert(0, str(Path(script).parent))
from sofa_check import Browser

open_page = Browser.open_page
def localized_page(self):
    open_page(self)
    self.go(base + "/")
    self.js(f"localStorage.setItem('sofa_lang', '{language}')")
    self.go(base + "/")
    self.until("phone language", f"document.documentElement.lang === '{language}' && document.querySelector('#langPick').value === '{language}'")
    print("Evening in", language, flush=True)

Browser.open_page = localized_page
sys.argv = [script, base]
runpy.run_path(script, run_name="__main__")
EVENING
else
  timeout 170 python3 "$root/crates/uk-songbook/tools/sofa_check.py" "$base" "$work/pictures" || result=$?
fi
if [ "$result" != 0 ]; then
  curl -fsS --max-time 5 "$base/api/controls" > "$work/controls-at-failure.json" || true
fi
curl -fsS --max-time 5 -H 'Content-Type: application/json' -d '{"action":"add","name":"Check finished"}' "$base/api/singers" >/dev/null
wait "$session"
cat "$work/check/check.json"
exit "$result"
