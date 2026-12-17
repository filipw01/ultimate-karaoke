#!/bin/sh
# Stands in for ffmpeg. Keeps a list of what it was asked for, and gives: for a look at a file ("s16le") a second of sound
# in the file's own format, for a preview (into a ".part" file) a clip, for a whole song its arguments as the "sound".
here="$(dirname "$0")"
for last in "$@"; do :; done
case "$*" in
*s16le*)
    echo look >> "$here/asked"
    case "$*" in *.mp3*) codec=mp3 ;; *) codec=vorbis ;; esac
    printf '  Duration: 00:00:01.00, start: 0.0\n  Stream #0:0: Audio: %s, 48000 Hz\n' "$codec" >&2
    echo sound
    ;;
*.part)
    echo clip >> "$here/asked"
    sleep 0.1
    head -c 70000 /dev/zero > "$last"
    printf '%s\n' "$@" > "$here/clip"
    ;;
*) printf '%s\n' "$@" ;;
esac
