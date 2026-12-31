#!/usr/bin/env bash
# Runs one heavy job at a time, only when the machine has room, inside a memory limit.
#
#   tools/heavy.sh cargo test -j 6
#   HEAVY_MEM=11G HEAVY_NEED_GB=13 tools/heavy.sh .venv/bin/python -m eval.run_eval ...   # a model run
#   HEAVY_NO_LOCK=1 HEAVY_MEM=4G tools/heavy.sh apps/desktop/tools/soak.sh               # long but light
#
# Why: on 2026-12-17 the machine froze under memory pressure and the owner had to switch it off. A job that
# grows past its limit is ended here, alone, instead of taking the desktop with it.
#
# HEAVY_MEM      most memory the job and its children may use (default 6G)
# HEAVY_NEED_GB  free memory that must be available before it starts (default: the limit plus 4)
#                Also 30 % of the swap must be free, or, with less (owner, 2026-12-23), 14 GB and the limit plus 6
#                must be available: files other work keeps in /tmp fill the swap while the memory itself is free
# HEAVY_NO_LOCK  1 = do not take the shared lock (only for jobs under 2 GB and one core)
# HEAVY_WAIT_MIN how long to wait for room before giving up with exit code 75 (default 45)
# HEAVY_NORMAL_PRIORITY  1 = the job runs at normal priority, still inside its memory limit. Only for a light
#                job that measures timing (a soak run of the app), never for a build or a model run
#
# The job does not inherit the lock, so a process it leaves behind cannot keep the lock held. A script that is
# itself running under this one may call it again for its steps: the inner call sees HEAVY_HELD, takes no lock
# (the outer call holds it) and gives its step a limit of its own.
set -uo pipefail

if [ "$#" -eq 0 ]; then
  sed -n '2,23p' "$0" >&2
  exit 64
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
if [ "$(uname -s)" = Darwin ]; then
  exec python3 "$root/tools/heavy-mac.py" "$@"
fi
# Windows hosted runners are disposable VMs with one job each, no systemd.
if [[ $(uname -s) == MINGW* && ${GITHUB_ACTIONS:-} == true && ${RUNNER_ENVIRONMENT:-} == github-hosted ]]; then
  export HEAVY_HELD=1
  exec "$@"
fi
mem="${HEAVY_MEM:-6G}"
mem_gb="${mem%[Gg]}"
need_gb="${HEAVY_NEED_GB:-$((mem_gb + 4))}"
wait_min="${HEAVY_WAIT_MIN:-45}"
low_swap_gb=$((mem_gb + 6 > 14 ? mem_gb + 6 : 14))

if [ "${HEAVY_NO_LOCK:-0}" != "1" ] && [ -z "${HEAVY_HELD:-}" ]; then
  mkdir -p "$root/local/locks"
  exec 9>"$root/local/locks/heavy.lock"
  flock 9
fi

waited=0
while :; do
  avail_gb=$(awk '/^MemAvailable:/{print int($2/1048576)}' /proc/meminfo)
  swap_free_pct=$(awk '/^SwapTotal:/{t=$2} /^SwapFree:/{f=$2} END{print (t ? int(100*f/t) : 100)}' /proc/meminfo)
  if [ "$avail_gb" -ge "$need_gb" ] && { [ "$swap_free_pct" -ge 30 ] || [ "$avail_gb" -ge "$low_swap_gb" ]; }; then
    break
  fi
  if [ "$waited" -ge "$((wait_min * 60))" ]; then
    echo "heavy: no room after ${wait_min} min (available ${avail_gb} GB, wanted ${need_gb}, or ${low_swap_gb} with less than 30 % of the swap free; swap free ${swap_free_pct} %)." >&2
    echo "heavy: do not run the job without this script. Do light work and try again later, or report it." >&2
    exit 75
  fi
  echo "heavy: waiting for room (available ${avail_gb} GB, wanted ${need_gb}; swap free ${swap_free_pct} %)" >&2
  sleep 30
  waited=$((waited + 30))
done

if systemd-run --user --scope --quiet --collect -- true 2>/dev/null; then
  if [ "${HEAVY_NORMAL_PRIORITY:-0}" = "1" ]; then
    HEAVY_HELD=1 systemd-run --user --scope --quiet --collect --expand-environment=no \
      -p "MemoryMax=$mem" -p MemorySwapMax=512M \
      -- "$@" 9>&-
  else
    HEAVY_HELD=1 systemd-run --user --scope --quiet --collect --expand-environment=no \
      -p "MemoryMax=$mem" -p MemorySwapMax=512M -p CPUWeight=20 -p IOWeight=20 \
      -- nice -n 10 "$@" 9>&-
  fi
  code=$?
else
  echo "heavy: no systemd scope here (a sandbox?), so no memory limit: run this command outside the sandbox." >&2
  exit 69
fi

if [ "$code" -eq 137 ]; then
  echo "heavy: the job was killed, most likely by its memory limit ($mem). Raise HEAVY_MEM only if the job really needs it." >&2
fi
exit "$code"
