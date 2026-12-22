#!/bin/bash
# Is HEAD whole? Exports the last commit into local/head/tree and builds and tests all of it there, so that nobody's
# uncommitted work helps or disturbs. Nothing is copied back. Each step goes through tools/heavy.sh by itself, so the
# script needs none around it. Start it outside a command sandbox. With names of steps only those run: crates packages app-page
# app engine creator-page load. Exit code 75: there was no room for a step, so it says nothing about HEAD; try later.
#
#   crates/check-head.sh            # everything; local/head/logs/<step>.log has the details
#   crates/check-head.sh packages   # HEAD again, but only this
set -u
cd "$(dirname "$0")/.." || exit 1
root="$PWD"
. crates/heavy-step.sh
head="$root/local/head"
tree="$head/tree"
mkdir -p "$tree" "$head/logs"
exec 9> "$head/running"
flock -n 9 || { echo "check-head.sh is running already"; exit 2; }

# By content, not by date: what is the same as last time is not built again. Only what builds leave behind may stay.
commit=$(git rev-parse --short HEAD)
export_to=$(mktemp -d -p "$head") || exit 1
git archive "$commit" | tar x -C "$export_to" || exit 1
rsync -rlpc --delete --exclude=/crates/target --exclude=/apps/desktop/src-tauri/target --exclude=node_modules \
  "$export_to/" "$tree/" || exit 1
rm -r "${export_to:?}"

# Exactly what the lock file says; only when it changed.
modules() {
  cmp -s "$1/package-lock.json" "$1/node_modules/.check-head-lock" && return
  (cd "$1" && heavy 3G npm ci --prefer-offline --no-audit --no-fund) && cp "$1/package-lock.json" "$1/node_modules/.check-head-lock"
}

crates() { cd "$tree/crates" && heavy 6G cargo test --workspace --locked --no-fail-fast -j 6; }
# Tests that measure the machine (shares of a core), alone, after everything else, with nothing of ours beside them.
load() { cd "$tree/crates" && heavy 6G cargo test --locked -j 6 -p uk-engine --test supervisor -- --ignored --test-threads 1; }
app-page() {
  modules "$tree/packages" && modules "$tree/apps/desktop" && cd "$tree/apps/desktop" || return
  local result=0
  heavy 4G npm run build || result=$?
  did_not_run $result && return $result
  heavy 4G npm test || result=$?
  heavy 4G npm run test:browser || result=$?
  return $result
}
# Tauri wants a page to pack in; app-page has built the real one if it could.
app() { mkdir -p "$tree/apps/desktop/dist" && cd "$tree/apps/desktop/src-tauri" && heavy 8G cargo test --locked --no-fail-fast -j 6; }
packages() {
  modules "$tree/packages" && cd "$tree/packages" || return
  local result=0
  heavy 4G npm run build --workspaces || result=$?
  did_not_run $result && return $result
  heavy 4G npm test --workspaces || result=$?
  heavy 4G npm run test:browser --workspaces --if-present || result=$?
  return $result
}
# The engine's own Python (see AGENTS.md); it must not write its byte code into the real folder.
engine() { cd "$tree/creator/backend" && heavy 2G "$root/.venv/bin/python" -m pytest -p no:cacheprovider; }
creator-page() { cd "$tree/creator/frontend" && heavy 1G npm test; }

steps=("$@")
[ $# = 0 ] && steps=(crates packages app-page app engine creator-page load)
failed=()
for step in "${steps[@]}"; do
  [[ " crates packages app-page app engine creator-page load " == *" $step "* ]] || { echo "There is no step $step"; exit 2; }
  log="$head/logs/$step.log"
  (set -o pipefail; "$step") > "$log" 2>&1 < /dev/null
  code=$?
  if did_not_run $code; then
    echo "$commit $step: did not run"
    grep '^heavy: ' "$log" | tail -n 2
    exit $code
  fi
  if [ $code = 0 ]; then result=passes; else result=FAILS; failed+=("$step"); fi
  echo "$commit $step: $result"
  grep -E '^heavy: (peak|the job was killed)' "$log" | sed 's/^heavy: /  /'
done

if [ ${#failed[@]} = 0 ]; then echo "HEAD $commit: whole (${steps[*]})"; else echo "HEAD $commit: FAILS in ${failed[*]}"; fi
[ ${#failed[@]} = 0 ]
