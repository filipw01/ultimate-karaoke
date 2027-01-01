#!/bin/bash
# Installs Ultimate Karaoke for this user on this Linux machine: no sudo, no system packages, no autostart.
#
#   tools/install-local.sh [<binary>] [--data-from <folder>] [--prefix <home>]
#   tools/install-local.sh --uninstall [--prefix <home>]
#
# <binary>: the app to install; without it the newest in local/releases/.
# --data-from <folder>: copies that data folder to ~/.config/UltimateKaraoke, only if that does not exist yet (never
#   overwrites or merges; logs/ and engine.lock stay behind). Without it the app makes its data folder itself.
# --prefix <home>: everything below this folder instead of $HOME (for tests).
#
# What it writes (below the home folder):
#   .local/share/ultimate-karaoke/   the binary, backend/ (the engine's source from HEAD), icon.png, VERSION, launch
#   .local/share/ultimate-karaoke.prev/   the install before this one (one generation)
#   .local/share/applications/ultimate-karaoke.desktop   the launcher
#   .local/share/icons/hicolor/<size>/apps/ultimate-karaoke.png   its icon, 16 to 512
#   .local/bin/ultimate-karaoke   a link to launch
# The engine's Python environment (.venv, about 3 GB) stays in this checkout and is not copied. --uninstall removes the
# app folder, its .prev, the launcher, the icons and the link, never the data.
set -euo pipefail
checkout=$(cd "$(dirname "$0")/.." && pwd)
prefix= binary= data_from= uninstall=
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) prefix=${2:?--prefix needs a folder}; shift 2 ;;
    --data-from) data_from=${2:?--data-from needs a folder}; shift 2 ;;
    --uninstall) uninstall=1; shift ;;
    -h | --help) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    -*) echo "Unknown option $1" >&2; exit 2 ;;
    *) binary=$1; shift ;;
  esac
done

if [ -n "$prefix" ]; then
  mkdir -p "$prefix"
  home=$(cd "$prefix" && pwd)
  share=$home/.local/share config=$home/.config
else
  home=$HOME
  share=${XDG_DATA_HOME:-$home/.local/share} config=${XDG_CONFIG_HOME:-$home/.config}
fi
app=$share/ultimate-karaoke
launcher=$share/applications/ultimate-karaoke.desktop
link=$home/.local/bin/ultimate-karaoke
icons=$share/icons/hicolor
data=$config/UltimateKaraoke

# The link is removed only when it is ours
remove_link() {
  if [ -L "$link" ] && [[ "$(readlink "$link")" == "$app/launch" ]]; then rm "$link"
  elif [ -e "$link" ] || [ -L "$link" ]; then echo "Left alone: $link is not this install's link." >&2
  fi
}

# Folders go only when nothing else is in them
remove_icons() {
  local icon
  for icon in "$icons"/*/apps/ultimate-karaoke.png; do
    [ -e "$icon" ] || continue
    rm "$icon"
    rmdir "$(dirname "$icon")" "$(dirname "$(dirname "$icon")")" 2> /dev/null || true
  done
  rmdir "$icons" "$share/icons" 2> /dev/null || true
}

if [ -n "$uninstall" ]; then
  rm -rf "$app" "$app.prev" "$app.new"
  rm -f "$launcher"
  remove_icons
  remove_link
  echo "Removed Ultimate Karaoke from $share."
  [ -d "$data" ] && echo "Your data stays in $data."
  exit 0
fi

if [ -z "$binary" ]; then
  binary=$(ls -t "$checkout"/local/releases/ultimate-karaoke-* 2> /dev/null | head -n 1) || true
  [ -n "$binary" ] || { echo "No binary given and none in $checkout/local/releases." >&2; exit 1; }
fi
[ -f "$binary" ] && [ -x "$binary" ] || { echo "$binary is not a program." >&2; exit 1; }
if [ -n "$data_from" ] && [ ! -d "$data_from" ]; then echo "$data_from is not a folder." >&2; exit 1; fi
if [ -e "$link" ] && ! { [ -L "$link" ] && [[ "$(readlink "$link")" == "$app/launch" ]]; }; then
  echo "$link exists and is not this install's link; move it away first." >&2
  exit 1
fi
# UK_INSTALL_PYTHON: another engine Python (for tests)
python=${UK_INSTALL_PYTHON:-$checkout/.venv/bin/python}
commit=$(git -C "$checkout" rev-parse --short HEAD)

# Everything is made beside the install first, then put in place
new=$app.new
rm -rf "$new"
mkdir -p "$new/backend"
cp "$binary" "$new/ultimate-karaoke"
git -C "$checkout" archive HEAD creator/backend | tar x -C "$new/backend" --strip-components=2
git -C "$checkout" show HEAD:apps/desktop/src-tauri/icons/icon.png > "$new/icon.png"
sizes="16 24 32 48 64 128 256"
mkdir "$new/icons"
for size in $sizes; do git -C "$checkout" show "HEAD:apps/desktop/src-tauri/icons/icon-$size.png" > "$new/icons/$size.png"; done
{
  echo "binary $(basename "$binary") sha256 $(sha256sum "$binary" | cut -d' ' -f1)"
  echo "engine from commit $commit"
  echo "installed $(date -Iseconds)"
} > "$new/VERSION"

cat > "$new/launch" <<LAUNCH
#!/bin/bash
# Starts Ultimate Karaoke as installed by tools/install-local.sh. Arguments go to the app.
here=\$(cd "\$(dirname "\$(readlink -f "\$0")")" && pwd)
python='$python'
if [ ! -x "\$python" ]; then
  echo "Ultimate Karaoke starts without its song engine: its Python environment is missing at \$python." >&2
  echo "It lives in the Ultimate Karaoke checkout; make it again there, or install again from where the checkout is now." >&2
  # Singing needs no engine: the app starts anyway and shows the engine as failed
fi
set -- "\$here/ultimate-karaoke" --engine-python "\$python" --engine-folder "\$here/backend" "\$@"
# The memory limit the owner's trial ran under, when there is a user systemd to give it
if command -v systemd-run > /dev/null && systemctl --user show-environment > /dev/null 2>&1; then
  exec systemd-run --user --scope --collect --quiet -p MemoryMax=14G -p MemorySwapMax=1G -- "\$@"
fi
exec "\$@"
LAUNCH
chmod 755 "$new/launch" "$new/ultimate-karaoke"

if [ -e "$app" ]; then
  rm -rf "$app.prev"
  mv "$app" "$app.prev"
fi
mv "$new" "$app"

# A desktop takes the nearest size, and the 512 one for everything larger
remove_icons
for size in $sizes; do install -Dm644 "$app/icons/$size.png" "$icons/${size}x$size/apps/ultimate-karaoke.png"; done
install -Dm644 "$app/icon.png" "$icons/512x512/apps/ultimate-karaoke.png"
# Tells a desktop that keeps a list of the icons that it is old
touch "$icons"

# GTK names the window after the program (the app does not set an application id): ultimate-karaoke
mkdir -p "$(dirname "$launcher")" "$(dirname "$link")"
cat > "$launcher" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Ultimate Karaoke Dev
Comment=Karaoke for the TV, with phones as remotes
Exec=$app/launch
Icon=ultimate-karaoke
Terminal=false
Categories=AudioVideo;Audio;Game;
StartupWMClass=ultimate-karaoke
DESKTOP
ln -sfn "$app/launch" "$link"

if [ -n "$data_from" ]; then
  if [ -e "$data" ]; then
    echo "Data: $data exists already and was left as it is; nothing was copied from $data_from."
  else
    mkdir -p "$data"
    tar c -C "$data_from" --exclude=./logs --exclude=./engine.lock . | tar x -C "$data"
    echo "Data: copied $data_from to $data (without logs/ and engine.lock)."
  fi
fi

echo "Installed Ultimate Karaoke in $app ($(head -n 1 "$app/VERSION"))."
[ -d "$app.prev" ] && echo "The install before is kept in $app.prev."
echo "Start it from the menu or with $link."
echo "The song engine's Python environment is not copied: it stays at $python, so this checkout must stay where it is."
[ -x "$python" ] || echo "Warning: $python is missing now; the app will say so when it starts." >&2
exit 0
