#!/bin/bash
# Builds Ultimate Karaoke in this folder on Linux (x86_64) or makes an installer on Apple Silicon.
# Run it again after every update. Only building the Mac disk image needs Homebrew.
#
#   tools/setup.sh               the app and its song engine
#   tools/setup.sh --no-engine   Linux only, just the app: enough to sing songs you have, not to make new ones
#   tools/setup.sh --check       only look whether this computer has what is needed
#
# What it makes, all of it in this folder: node_modules/ (the page's packages), apps/desktop/dist/ (the page),
# apps/desktop/src-tauri/target/ (the program), .venv/ (the engine's Python packages) and local/setup/ (a Python 3.12 of its
# own). The AI models are not fetched here; the app asks before it does.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
engine=1 only_check=
for word in "$@"; do
  case "$word" in
    --no-engine) engine= ;;
    --check) only_check=1 ;;
    -h | --help) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    *) echo "Unknown option $word" >&2; exit 2 ;;
  esac
done

missing=()
need() { command -v "$1" > /dev/null || missing+=("$2"); }
need cargo "Rust: https://rustup.rs"
need node "Node.js 22.12 or newer: https://nodejs.org"
need npm "npm, which comes with Node.js"
if command -v node > /dev/null && ! node -e 'const [a, b] = process.versions.node.split(".").map(Number); process.exit(a > 22 || (a === 22 && b >= 12) ? 0 : 1)'; then
  missing+=("a newer Node.js: 22.12 or later, this is $(node --version)")
fi
if [ "$(uname -s)" = Darwin ]; then
  [ "$(uname -m)" = arm64 ] || { echo "The Mac installer requires Apple Silicon." >&2; exit 1; }
  [ -n "$engine" ] || { echo "The Mac installer always includes the engine." >&2; exit 2; }
  need python3 "Python 3"
  need uv "uv"
  for formula in mpv portaudio ffmpeg ffmpeg@7 sdl3; do
    [ -d "/opt/homebrew/opt/$formula" ] || missing+=("brew install $formula")
  done
  need cc "Xcode Command Line Tools"
  if [ ${#missing[@]} -gt 0 ]; then
    printf 'Missing: %s\n' "${missing[@]}" >&2
    exit 1
  fi
  echo "Ready to build the Apple Silicon installer."
  [ -z "$only_check" ] || exit 0
  exec tools/mac/build.sh
fi
libraries=$(PATH=$PATH:/usr/sbin:/sbin ldconfig -p)
library() { grep -qE "$1" <<< "$libraries" || missing+=("$2"); }
[ "$(uname -sm)" = "Linux x86_64" ] || { echo "This script is for Linux on x86_64; this is $(uname -sm)." >&2; exit 1; }
need cc "a C compiler (gcc)"
need ffmpeg "ffmpeg"
need ffprobe "ffprobe, which comes with ffmpeg"
library 'libmpv\.so\.[12]' "libmpv (plays the songs)"
library 'libportaudio\.so\.2' "PortAudio (hears the microphones)"
if ! command -v pkg-config > /dev/null; then missing+=("pkg-config")
else
  pkg-config --exists webkit2gtk-4.1 || missing+=("the development files of WebKitGTK 4.1 (the window)")
  pkg-config --exists gtk+-3.0 || missing+=("the development files of GTK 3")
fi
[ -z "$engine" ] || python3 -c 'import venv, ensurepip' 2> /dev/null || missing+=("python3 with its venv module")
if [ ${#missing[@]} -gt 0 ]; then
  echo "Missing on this computer:" >&2
  printf '  - %s\n' "${missing[@]}" >&2
  echo "README.md, \"What you need\", has the packages' names." >&2
  exit 1
fi
echo "This computer has what is needed."
[ -z "$only_check" ] || exit 0

echo; echo "1. The page"
(cd packages && npm ci --no-audit --no-fund)
(cd apps/desktop && npm ci --no-audit --no-fund && npm run build)

echo; echo "2. The program (the first time takes a while)"
cargo build --release --locked --features tauri/custom-protocol --manifest-path apps/desktop/src-tauri/Cargo.toml

if [ -n "$engine" ]; then
  echo; echo "3. The song engine"
  # The engine needs Python 3.12, which few systems still have. uv fetches one, into this folder only.
  tools=$root/local/setup
  export UV_PYTHON_INSTALL_DIR=$tools/python UV_CACHE_DIR=$tools/cache UV_PYTHON_PREFERENCE=only-managed UV_NO_CONFIG=1
  mkdir -p "$tools"
  [ -x "$tools/uv/bin/uv" ] || { python3 -m venv "$tools/uv" && "$tools/uv/bin/python" -m pip install --quiet --disable-pip-version-check uv; }
  uv=$tools/uv/bin/uv
  "$uv" python install --no-bin 3.12
  [ -x .venv/bin/python ] || "$uv" venv --python 3.12 .venv
  # The versions this app was tested with; PyTorch for the processor comes from its own server
  "$uv" pip install --python .venv/bin/python -r creator/backend/requirements-lock/linux-x86_64-py3.12.txt \
    --extra-index-url https://download.pytorch.org/whl/cpu --index-strategy unsafe-best-match
  rm -rf "$tools/cache"
  .venv/bin/python -c 'import fastapi, librosa, onnxruntime, torch, demucs, whisperx' 2> /dev/null ||
    { echo "The engine's packages are there but do not load. This says why:  .venv/bin/python -c 'import whisperx'" >&2; exit 1; }
fi

echo
echo "Ready. Start it:                  apps/desktop/src-tauri/target/release/ultimate-karaoke"
echo "Or put it in your programs menu:  tools/install-local.sh apps/desktop/src-tauri/target/release/ultimate-karaoke"
