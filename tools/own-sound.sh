#!/bin/bash
# Runs a command against a sound server of its own: PipeWire, WirePlumber's policy and pipewire-pulse, with no hardware, in a
# folder of their own. The owner's sound server sees none of its outputs, and none of the owner's programs can move into
# them. Its only output at the start is the silent auto_null; make others with pactl, as usual. See README.md.
#   tools/own-sound.sh <command...>
# Environment for the command: PIPEWIRE_RUNTIME_DIR and PULSE_SERVER (pactl, parec, pw-*, mpv, PortAudio through ALSA's
# pipewire plugin all follow them) and UK_OWN_SOUND (set: inside). Inside already: runs the command as it is.
# OWN_SOUND_LOGS: a folder for the servers' logs (default: removed with the rest).
set -u
[ $# -gt 0 ] || { echo "usage: tools/own-sound.sh <command...>" >&2; exit 2; }
[ -z "${UK_OWN_SOUND:-}" ] || exec "$@"
here=$(mktemp -d "${TMPDIR:-/tmp}/uk-sound.XXXXXX") || exit 1
chmod 700 "$here"
logs=${OWN_SOUND_LOGS:-$here/logs}
mkdir -p "$logs" "$here/state" "$here/config"
servers=()
end() {
  [ ${#servers[@]} -eq 0 ] || kill -TERM "${servers[@]}" 2>/dev/null
  for _ in $(seq 20); do kill -0 "${servers[@]}" 2>/dev/null || break; sleep 0.1; done
  [ ${#servers[@]} -eq 0 ] || kill -KILL "${servers[@]}" 2>/dev/null
  wait 2>/dev/null
  rm -rf "$here"
}
trap end EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
# No session bus: nothing of the owner's desktop is asked, and nothing outlives this. --pdeathsig: the servers end with this
# script even when it is killed.
start() {
  env -u DISPLAY -u WAYLAND_DISPLAY XDG_RUNTIME_DIR="$here" PIPEWIRE_RUNTIME_DIR="$here" XDG_STATE_HOME="$here/state" \
    XDG_CONFIG_HOME="$here/config" DBUS_SESSION_BUS_ADDRESS="unix:path=$here/no-bus" \
    setpriv --pdeathsig KILL "$@" >> "$logs/$(basename "$1").log" 2>&1 &
  servers+=($!)
}
start /usr/bin/pipewire
for _ in $(seq 50); do [ -S "$here/pipewire-0" ] && break; sleep 0.1; done
start /usr/bin/wireplumber --profile=policy
start /usr/bin/pipewire-pulse
export PIPEWIRE_RUNTIME_DIR=$here PULSE_SERVER=unix:$here/pulse/native UK_OWN_SOUND=$here
# Ready when the policy has chosen its default output
for _ in $(seq 100); do [ -n "$(pactl get-default-sink 2>/dev/null)" ] && break; sleep 0.1; done
[ -n "$(pactl get-default-sink 2>/dev/null)" ] || { echo "own-sound: the sound server did not start (logs: $logs)" >&2; exit 1; }
"$@"
