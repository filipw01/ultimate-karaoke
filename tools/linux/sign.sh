#!/usr/bin/env bash
# Sign the exact verified download. A test key is valid only for the disposable updater test.
set -euo pipefail
cd "$(dirname "$0")/../.."
if [[ -z ${HEAVY_HELD:-} ]]; then exec tools/heavy.sh tools/linux/sign.sh "$@"; fi
tag=${1:?Pass the release tag}
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || exit 2
image="$PWD/local/Ultimate-Karaoke-x86_64.AppImage"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$work" && "$image" --appimage-extract usr/VERSION)
[[ $(cat "$work/squashfs-root/usr/VERSION") == "$tag $(git rev-parse HEAD)" ]]
if [[ -n ${UK_TEST_PUBLIC_KEY:-} ]]; then
  printf '%s' "$UK_TEST_PUBLIC_KEY" | base64 -d > "$work/pub"
else
  jq -er .plugins.updater.pubkey apps/desktop/src-tauri/tauri.conf.json | base64 -d > "$work/pub"
fi
minisign -S -s "${UK_SIGNING_KEY_FILE:?Missing signing key}" -m "$image" -x "$work/sig" -t "version:${tag#v}"
minisign -V -p "$work/pub" -m "$image" -x "$work/sig"
jq -n --arg version "${tag#v}" --arg signature "$(base64 -w0 "$work/sig")" \
  '{version: $version, signature: $signature}' > local/linux-x86_64.json
