#!/bin/bash
# Package the release built from this checkout. Only tracked backend files go in.
set -euo pipefail
cd "$(dirname "$0")/../.."
[[ $(uname -sm) == 'Darwin arm64' ]] || exit 1
mkdir -p local
work=$(mktemp -d "$PWD/local/package.XXXXXX")
trap 'rm -rf "$work"' EXIT
image="$work/image"
version=$(plutil -extract CFBundleShortVersionString raw tools/mac/Info.plist)
# Without a release tag it is a development version: an app of its own beside the installed one, named as such
commit=$(git rev-parse --short HEAD)
tag=${1:-v$version-dev.g$commit}
name="Ultimate Karaoke"
if [[ $tag == *-dev.* ]]; then name+=" Dev"; fi
app="$image/$name.app"
[[ $tag == "v$version" || $tag == "v$version-"* ]] && [[ $tag =~ ^v[0-9A-Za-z.-]+$ ]] || {
  echo "Tag $tag does not match app version $version" >&2
  exit 1
}
resources="$app/Contents/Resources"
mkdir -p "$resources/backend" "$app/Contents/MacOS" "$work/karaoke.iconset"
cp apps/desktop/src-tauri/target/release/ultimate-karaoke "$app/Contents/MacOS/"
cp tools/mac/Info.plist "$app/Contents/"
if [[ $name == *" Dev" ]]; then
  plutil -replace CFBundleName -string "$name" "$app/Contents/Info.plist"
  plutil -replace CFBundleIdentifier -string app.ultimate-karaoke.desktop.dev "$app/Contents/Info.plist"
fi
cp LICENSE THIRD-PARTY.md "$resources/"
git archive HEAD creator/backend | tar -xf - -C "$resources/backend" --strip-components=2

for size in 16 32 128 256 512; do
  for scale in 1 2; do
    suffix=
    if [[ $scale == 2 ]]; then suffix=@2x; fi
    sips -Z $((size * scale)) apps/desktop/src-tauri/icons/icon.png \
      --out "$work/karaoke.iconset/icon_${size}x${size}$suffix.png" >/dev/null
  done
done
iconutil -c icns "$work/karaoke.iconset" -o "$resources/karaoke.icns"
tools/mac/runtime.sh "$work/runtime"
mv "$work/runtime/python" "$resources/python"
python3 tools/mac/native.py "$app/Contents"
curl -fsSL --retry 3 https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_macos -o "$work/yt-dlp"
(cd "$work" && echo '1f5896e8d8f6a29c97ce1b9831923284cbe852d086a52b9d7286065e5bbed619  yt-dlp' | shasum -a 256 -c -)
install -m 755 "$work/yt-dlp" "$resources/natives/yt-dlp"
minimum=$(otool -l "$app/Contents/Frameworks/"*.dylib "$resources/natives/ffmpeg" "$resources/natives/ffprobe" \
  | awk '/^ *minos / {print $2}' | sort -V | tail -1)
plutil -insert LSMinimumSystemVersion -string "$minimum" "$app/Contents/Info.plist"
echo "$tag $(git rev-parse HEAD)" > "$resources/VERSION"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
ln -s /Applications "$image/Applications"
file="Ultimate-Karaoke-$tag-arm64.dmg"
hdiutil create -quiet -volname "$name" -fs HFS+ -srcfolder "$image" -format UDZO "$work/$file"
hdiutil verify -quiet "$work/$file"
mv "$work/$file" "local/$file"
echo "Ready: $PWD/local/$file"
