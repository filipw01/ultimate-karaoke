#!/usr/bin/env bash
# Stage only release files, never a developer's virtual environment or song library.
set -euo pipefail
: "${HEAVY_HELD:?Run tools/linux/build.sh}"
mkdir -p local
work=$(mktemp -d "$PWD/local/linux.XXXXXX")
trap 'rm -rf "$work"' EXIT
app=$work/AppDir
usr=$app/usr
mkdir -p "$usr"/{bin,lib,backend}
install tools/linux/AppRun "$app/"
install apps/desktop/src-tauri/target/release/ultimate-karaoke /usr/bin/{ffmpeg,ffprobe} "$usr/bin/"
cp apps/desktop/src-tauri/icons/icon-256.png "$app/ultimate-karaoke.png"
ln -s ultimate-karaoke.png "$app/.DirIcon"
cat > "$app/ultimate-karaoke.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Ultimate Karaoke
Exec=ultimate-karaoke
Icon=ultimate-karaoke
Categories=AudioVideo;Audio;
DESKTOP
echo "$1 $(git rev-parse HEAD)" > "$usr/VERSION"
git archive HEAD creator/backend | tar -xf - -C "$usr/backend" --strip-components=2

# Keep the desktop's graphics drivers, GTK, WebKit and libc. Bring the media stack.
lib=/usr/lib/x86_64-linux-gnu
cp -L "$lib"/{libmpv.so.2,libportaudio.so.2} "$usr/lib/"
ldd "$usr/bin/ultimate-karaoke" | awk '/=> \// {print $1}' | sort -u > "$work/host"
ldd "$usr"/lib/* "$usr"/bin/ff* | awk '/=> \// {print $3}' | sort -u |
while read -r path; do
  name=${path##*/}
  if grep -Fxq "$name" "$work/host"; then continue; fi
  case "$name" in libGL*|libEGL*|libdrm*|libgbm*|libvulkan*|libwayland*|libX*|libxcb*) continue;; esac
  cp -L "$path" "$usr/lib/"
done
uv python install --no-bin --install-dir "$work/managed" cpython-3.12.16-linux-x86_64-gnu
mv "$work/managed"/cpython-3.12.16-linux-x86_64-gnu "$usr/python"
site="$usr/python/lib/python3.12/site-packages"
mv "$site" "$work/original"
uv pip install --no-config --link-mode copy --python "$usr/python/bin/python3.12" --target "$site" \
  -r creator/backend/requirements-lock/linux-x86_64-py3.12.txt \
  --extra-index-url https://download.pytorch.org/whl/cpu --index-strategy unsafe-best-match
mv "$site/bin" "$work/entrypoints"
find "$usr/python" -name '*.pyc' -delete
curl -fsSL --retry 3 https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux -o "$usr/bin/yt-dlp"
echo "57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a  $usr/bin/yt-dlp" | sha256sum -c -
chmod +x "$usr/bin/yt-dlp"

curl -fsSL -H 'Accept: application/octet-stream' https://api.github.com/repos/AppImage/type2-runtime/releases/assets/657374641 -o "$work/runtime"
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $work/runtime" | sha256sum -c -
image="$work/Ultimate-Karaoke-x86_64.AppImage"
mksquashfs "$app" "$image" -noappend -no-progress -all-root -comp zstd -b 1M -offset "$(stat -c%s "$work/runtime")"
dd if="$work/runtime" of="$image" conv=notrunc status=none
chmod +x "$image"
# Keep one file below the GitHub release asset limit.
[[ $(stat -c%s "$image") -lt 2147483648 ]] || { echo "AppImage exceeds 2 GiB" >&2; exit 1; }
mv "$image" local/
