#!/usr/bin/env bash
# Draws every icon file from icon.svg and icon-small.svg. Needs ImageMagick with librsvg, and icotool (icoutils).
set -euo pipefail
cd "$(dirname "$0")"
pages=../../../../crates/uk-songbook/pages
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
draw() { magick -background none -density "$3" "$1" -resize "$2x$2" -depth 8 -strip "PNG32:$4"; }

draw icon.svg 512 384 icon.png
# The sizes of a Linux icon theme: tools/install-local.sh installs them, and the window has them itself
for size in 16 24 32; do draw icon-small.svg "$size" 1200 "icon-$size.png"; done
for size in 48 64 128 256; do draw icon.svg "$size" 384 "icon-$size.png"; done
# 256 stays a PNG inside the file, which is what keeps it small
icotool --create --output=icon.ico icon-{16,24,32,48,64,128}.png --raw=icon-256.png

# The phone page. iPhones round the corners themselves and show black where a picture is see-through: ground up to the edge.
cp icon-small.svg "$pages/favicon.svg"
sed 's|<rect x="16" y="16" width="480" height="480" rx="112"|<rect width="512" height="512"|' icon.svg > "$work/touch.svg"
magick -density 384 "$work/touch.svg" -resize 180x180 -alpha off -depth 8 -strip -define png:compression-level=9 "PNG24:$pages/apple-touch-icon.png"
