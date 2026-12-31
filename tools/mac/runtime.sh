#!/bin/bash
# Prepare a fresh, relocatable interpreter. Never copy a developer's environment.
set -euo pipefail
out=$1
lock=creator/backend/requirements-lock/macos-arm64-py3.12.txt
mkdir -p "$out"
uv python install --no-bin --install-dir "$out/managed" 3.12.16
mv "$out/managed"/cpython-3.12.16-macos-aarch64-none "$out/python"
python="$out/python/bin/python3.12"
uv pip install --no-config --link-mode copy --python "$python" --target "$out/packages" -r "$lock"
site="$out/python/lib/python3.12/site-packages"
mv "$site" "$out/original-site"
mv "$out/packages" "$site"
# Entry points installed by pip embed the absolute build path. The app runs modules.
mv "$site/bin" "$out/entrypoints"
find "$out/python" -name '*.pyc' -delete
