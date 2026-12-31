#!/bin/bash
# package.sh appends the signed app to this script.
set -euo pipefail
export PATH="/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"
die() { echo "$*" >&2; exit 1; }
[[ $(uname -sm) == 'Darwin arm64' ]] || die "Requires an Apple Silicon Mac."
command -v brew >/dev/null || die "Install Homebrew from https://brew.sh first."
app="$HOME/Applications/Ultimate Karaoke.app"
runtime="$HOME/Library/Application Support/Ultimate Karaoke Engine"
[[ ! -e "$app" && ! -L "$app" ]] || die "Already installed. Quit and move $app aside before installing again."
mkdir -p "$HOME/Applications"
work=$(mktemp -d "$HOME/Applications/.karaoke.XXXXXX")
trap 'rm -rf "$work"' EXIT
start=$(awk '/^__ARCHIVE__$/ {print NR+1; exit}' "$0")
tail -n +"$start" "$0" > "$work/app.tgz"
[[ $(shasum -a 256 "$work/app.tgz" | cut -d' ' -f1) == ARCHIVE_SHA256 ]] || die "Damaged installer."
tar -xzf "$work/app.tgz" -C "$work"
bundle="$work/Ultimate Karaoke.app"
codesign --verify --strict "$bundle"
missing=()
for formula in mpv portaudio ffmpeg ffmpeg@7 yt-dlp uv; do
  [[ -d "/opt/homebrew/opt/$formula" ]] || missing+=("$formula")
done
if (( ${#missing[@]} )); then brew install "${missing[@]}"; fi
[[ -x "$runtime/venv/bin/python" ]] || uv venv --python 3.12 "$runtime/venv"
resources="$bundle/Contents/Resources"
uv pip install --python "$runtime/venv/bin/python" -r "$resources/backend/requirements-lock/macos-arm64-py3.12.txt"
"$resources/engine" -c 'import fastapi, librosa, onnxruntime, torch, demucs, whisperx, torchcodec'
mv "$bundle" "$app"
echo "Installed. Open $app in Finder."
exit 0
__ARCHIVE__
