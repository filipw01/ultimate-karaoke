#!/bin/bash
# Does the Rust code compile for Windows and macOS? Checked on Linux, with a C compiler that writes empty files, so
# neither C code nor linking is checked. See README.md. Arguments go to cargo, for example: -p uk-store --offline
#
#   rustup target add x86_64-pc-windows-msvc aarch64-apple-darwin
#   flock local/locks/heavy.lock crates/check-platforms.sh
set -u
cd "$(dirname "$0")" || exit 1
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
chmod +x "$fake/cc" "$fake/ar"

export SDKROOT="$fake/sdk"
what=("$@")
[[ " $* " == *" -p "* ]] || what+=(--workspace)
failed=0
for target in x86_64-pc-windows-msvc aarch64-apple-darwin; do
  echo "== $target"
  name="${target//-/_}"
  export "CC_$name=$fake/cc" "CXX_$name=$fake/cc" "AR_$name=$fake/ar"
  nice -n 10 cargo check -j 6 --all-targets --keep-going --target "$target" "${what[@]}" || failed=1
done
exit $failed
