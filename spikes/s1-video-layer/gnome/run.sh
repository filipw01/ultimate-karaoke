#!/usr/bin/env bash
# One run of the app under Ubuntu's GNOME Shell, headless, in a container: no network, nothing of the desktop's shared
# except the GPU. usage: gnome/run.sh <name> <app arguments…>   env: MONITORS=3 SCALE= CLICKS="x,y …" X11=1 LIMIT=60
cd "$(dirname "$(readlink -f "$0")")/.."; n=$1; shift; mkdir -p out
podman run --rm --name uk-gnome-$$ --network none --device /dev/dri --security-opt label=disable --memory 4g --shm-size 1g \
  -v "$PWD:/s1:ro" -v "$PWD/out:/s1/out" -v "$(readlink -f ../../local/media):/media:ro" -w /s1 \
  -e MONITORS="${MONITORS:-3}" -e CLICKS="${CLICKS:-}" -e X11="${X11:-0}" -e LIMIT="${LIMIT:-60}" -e SCALE="${SCALE:-}" -e SHOT_AT="${SHOT_AT:-5}" -e DRI_PRIME="${DRI_PRIME:-}" -e WAYLAND_DEBUG="${WAYLAND_DEBUG:-}" \
  localhost/uk-gnome timeout -k 3 $((${LIMIT:-60} + 20)) bash gnome/inner.sh "$n" "$@"
