#!/bin/sh
# Stands in for ffmpeg: writes its process id down, then gives "sound" for as long as it is let.
echo "$$" >> "$(dirname "$0")/pids"
exec cat /dev/zero
