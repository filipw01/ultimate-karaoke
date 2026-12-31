#!/bin/bash
# Package the release built from this checkout. Only tracked backend files go in.
set -euo pipefail
cd "$(dirname "$0")/../.."
[[ $(uname -sm) == 'Darwin arm64' ]] || exit 1
mkdir -p local
work=$(mktemp -d "$PWD/local/package.XXXXXX")
trap 'rm -rf "$work"' EXIT
app="$work/Ultimate Karaoke.app"
resources="$app/Contents/Resources"
mkdir -p "$resources/backend" "$app/Contents/MacOS" "$work/karaoke.iconset"
cp apps/desktop/src-tauri/target/release/ultimate-karaoke "$app/Contents/MacOS/"
cp tools/mac/Info.plist "$app/Contents/"
cp tools/mac/engine LICENSE THIRD-PARTY.md "$resources/"
git archive HEAD creator/backend | tar -xf - -C "$resources/backend" --strip-components=2
cp creator/backend/requirements-lock/macos-arm64-py3.12.txt "$resources/backend/requirements-lock/"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    suffix=
    if [[ $scale == 2 ]]; then suffix=@2x; fi
    sips -Z $((size * scale)) apps/desktop/src-tauri/icons/icon.png \
      --out "$work/karaoke.iconset/icon_${size}x${size}$suffix.png" >/dev/null
  done
done
iconutil -c icns "$work/karaoke.iconset" -o "$resources/karaoke.icns"
codesign --force --sign - "$app"
COPYFILE_DISABLE=1 tar -czf "$work/app.tgz" -C "$work" "Ultimate Karaoke.app"
sha=$(shasum -a 256 "$work/app.tgz" | cut -d' ' -f1)
sed "s/ARCHIVE_SHA256/$sha/" tools/mac/install.sh > "$work/install.command"
cat "$work/app.tgz" >> "$work/install.command"
chmod 755 "$work/install.command"
mv "$work/install.command" local/Install-Ultimate-Karaoke.command
