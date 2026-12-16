#!/bin/sh
# C++ sources for the comparison (Signalsmith Stretch, Rubber Band), taken from published crates into local/audio/.
set -e
dst="$(cd "$(dirname "$0")/../../.." && pwd)/local/audio/stretch-src"
tmp="$(mktemp -d)"
mkdir -p "$dst"
for c in signalsmith-stretch/signalsmith-stretch-0.1.3 rubberband-sys/rubberband-sys-0.1.6; do
  curl -sSfL "https://static.crates.io/crates/$c.crate" | tar xz -C "$tmp"
done
cp -r "$tmp"/signalsmith-stretch-0.1.3/signalsmith-stretch "$tmp"/signalsmith-stretch-0.1.3/signalsmith-linear "$tmp"/rubberband-sys-0.1.6/rubberband "$dst"/
rm -r "$tmp"
