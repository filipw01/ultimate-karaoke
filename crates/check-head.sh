#!/bin/bash
# Is HEAD whole? Exports the last commit into local/head/tree and builds and tests all of it there, so that nobody's
# uncommitted work helps or disturbs. Nothing is copied back. Takes the heavy lock itself, once per step: do NOT start it
# under the lock. With names of steps only those run: crates app-page app packages engine creator-page
#
#   crates/check-head.sh            # everything; local/head/logs/<step>.log has the details
#   crates/check-head.sh packages   # HEAD again, but only this
set -u
cd "$(dirname "$0")/.." || exit 1
root="$PWD"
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

# One heavy job at a time. `9>&-`: what a step leaves running must not keep this script's own lock.
heavy() { flock "$root/local/locks/heavy.lock" nice -n 10 "$@" 9>&-; }
# Exactly what the lock file says; only when it changed.
modules() {
  cmp -s "$1/package-lock.json" "$1/node_modules/.check-head-lock" && return
  (cd "$1" && heavy npm ci --prefer-offline --no-audit --no-fund) && cp "$1/package-lock.json" "$1/node_modules/.check-head-lock"
}

crates() { cd "$tree/crates" && heavy cargo test --workspace --locked --no-fail-fast -j 6; }
app-page() {
  modules "$tree/packages" && modules "$tree/apps/desktop" && cd "$tree/apps/desktop" || return
  local result=0
  heavy npm run build || result=1
  heavy npm test || result=1
  return $result
}
# Tauri wants a page to pack in; app-page has built the real one if it could.
app() { mkdir -p "$tree/apps/desktop/dist" && cd "$tree/apps/desktop/src-tauri" && heavy cargo test --locked --no-fail-fast -j 6; }
packages() {
  modules "$tree/packages" && cd "$tree/packages" || return
  local result=0
  heavy npm run build --workspaces || result=1
  heavy npm test --workspaces || result=1
  return $result
}
# The engine's own Python (see AGENTS.md); it must not write its byte code into the real folder.
engine() { cd "$tree/creator/backend" && heavy "$root/.venv/bin/python" -m pytest -p no:cacheprovider; }
creator-page() { cd "$tree/creator/frontend" && heavy npm test; }

steps=("$@")
[ $# = 0 ] && steps=(crates packages app-page app engine creator-page)
failed=()
for step in "${steps[@]}"; do
  [[ " crates packages app-page app engine creator-page " == *" $step "* ]] || { echo "There is no step $step"; exit 2; }
  if (set -o pipefail; "$step") > "$head/logs/$step.log" 2>&1 < /dev/null; then result=passes; else result=FAILS; failed+=("$step"); fi
  echo "$commit $step: $result"
done

if [ ${#failed[@]} = 0 ]; then echo "HEAD $commit: whole (${steps[*]})"; else echo "HEAD $commit: FAILS in ${failed[*]}"; fi
[ ${#failed[@]} = 0 ]
