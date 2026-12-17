#!/bin/bash
# Does the Rust code compile for Windows and macOS? Checked on Linux, with a C compiler that writes empty files, so
# neither C code nor linking is checked. See README.md. Arguments go to cargo, for example: -p uk-store --offline
# Without -p: all crates and the app; -p ultimate-karaoke is the app alone.
#
#   rustup target add x86_64-pc-windows-msvc aarch64-apple-darwin
#   crates/check-platforms.sh
#
# Each check goes through tools/heavy.sh by itself: do NOT start the script under it, and start it outside a command
# sandbox. Exit code 75: there was no room, so nothing is said about the code; try later.
set -u
cd "$(dirname "$0")" || exit 1
. ./heavy-step.sh
refuse_to_be_wrapped
fake="$PWD/target/fake-compiler"
mkdir -p "$fake/sdk"

cat > "$fake/cc" <<'CC'
#!/bin/bash
previous=
for argument in "$@"; do
  case "$argument" in -Fo*) : > "${argument#-Fo}" ;; esac
  [ "$previous" = -o ] && : > "$argument"
  previous="$argument"
done
CC
cat > "$fake/ar" <<'AR'
#!/bin/bash
for argument in "$@"; do case "$argument" in [-/][oO][uU][tT]:*) : > "${argument#*:}"; exit ;; esac; done
for argument in "$@"; do case "$argument" in *.a | *.lib) : > "$argument"; exit ;; esac; done
AR
# For the app's Windows resources (icon, version): also writes an empty file.
cat > "$fake/rc" <<'RC'
#!/bin/bash
echo "Resource Converter, knows no-preprocess"
previous=
for argument in "$@"; do [ "$previous" = /fo ] && : > "$argument"; previous="$argument"; done
RC
chmod +x "$fake/cc" "$fake/ar" "$fake/rc"

export SDKROOT="$fake/sdk"
app=../apps/desktop/src-tauri/Cargo.toml
failed=0
check_app() {
  # The Windows build needs an .ico. While there is none, an empty one shows what else there is to say; it still fails.
  if [[ "$target" == *windows* && ! -e ../apps/desktop/src-tauri/icons/icon.ico ]]; then
    echo "error: apps/desktop/src-tauri/icons/icon.ico is missing, so the app does not build on Windows"
    failed=1
    base64 -d > "$fake/icon.ico" <<< "AAABAAEAEBAAAAEAIABLAAAAFgAAAIlQTkcNChoKAAAADUlIRFIAAAAQAAAAEAgGAAAAH/P/YQAAABJJREFUeNpjYBgFo2AUjAIIAAAEEAABr0WILAAAAABJRU5ErkJggg=="
    local -x TAURI_CONFIG="{\"bundle\":{\"icon\":[\"$fake/icon.ico\"]}}"
  fi
  mkdir -p ../apps/desktop/dist # Tauri packs a page in; an empty folder is enough.
  check --manifest-path "$app" "$@"
}
check() {
  heavy 6G cargo check -j 6 --all-targets --keep-going --target "$target" "$@"
  local code=$?
  did_not_run $code && exit $code
  [ $code = 0 ] || failed=1
}
for target in x86_64-pc-windows-msvc aarch64-apple-darwin; do
  echo "== $target"
  name="${target//-/_}"
  export "CC_$name=$fake/cc" "CXX_$name=$fake/cc" "AR_$name=$fake/ar" "RC_$name=$fake/rc"
  case " $* " in
    *" -p ultimate-karaoke "*) check_app "$@" ;;
    *" -p "*) check "$@" ;;
    *) check --workspace "$@"; check_app "$@" ;;
  esac
done
exit $failed
