#!/bin/bash
# Sign exactly the bundle shipped in the DMG. Never place the signing key in a build artifact.
set -euo pipefail
cd "$(dirname "$0")/../.."
tag=${1:?Pass the release tag}
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || exit 2
if [[ -z ${HEAVY_HELD:-} ]]; then
  exec tools/heavy.sh tools/mac/sign.sh "$tag"
fi
key=${UK_SIGNING_KEY_FILE:?Set UK_SIGNING_KEY_FILE to the private Minisign key}
work=$(mktemp -d "$PWD/local/sign.XXXXXX")
mount="$work/mount"
cleanup() {
  if [[ -n ${attached:-} ]]; then hdiutil detach "$mount" || return 1; fi
  rm -rf "$work"
}
trap cleanup EXIT
hdiutil attach -nobrowse -readonly -mountpoint "$mount" "local/Ultimate-Karaoke-$tag-arm64.dmg"
attached=1
app="$mount/Ultimate Karaoke.app"
codesign --verify --deep --strict "$app"
[[ $(cat "$app/Contents/Resources/VERSION") == "$tag $(git rev-parse HEAD)" ]]
minimum=$(plutil -extract LSMinimumSystemVersion raw "$app/Contents/Info.plist")
archive=Ultimate-Karaoke-arm64.app.tar.gz
COPYFILE_DISABLE=1 tar -czf "$work/$archive" -C "$mount" "Ultimate Karaoke.app"
hdiutil detach "$mount"
attached=
minisign -S -s "$key" -m "$work/$archive" -x "$work/signature" -t "version:${tag#v}"
python3 - "$work" "${tag#v}" "$minimum" <<'PY'
import base64
import json
from pathlib import Path
import sys

work = Path(sys.argv[1])
config = json.loads(Path("apps/desktop/src-tauri/tauri.conf.json").read_text())
(work / "public").write_bytes(base64.b64decode(config["plugins"]["updater"]["pubkey"]))
manifest = dict(version=sys.argv[2], minimum=sys.argv[3], signature=base64.b64encode((work / "signature").read_bytes()).decode())
(work / "macos-arm64.json").write_text(json.dumps(manifest) + "\n")
PY
minisign -V -p "$work/public" -m "$work/$archive" -x "$work/signature"
mv "$work/$archive" "$work/macos-arm64.json" local/
