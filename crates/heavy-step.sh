# For the check scripts here, which run each of their steps through tools/heavy.sh: the lock is free between two steps, and
# the memory limit applies to each. Source it.

HEAVY_SH="$(dirname "${BASH_SOURCE[0]}")/../tools/heavy.sh"
HEAVY_SH="$(realpath "$HEAVY_SH")"
readonly HEAVY_SH NOT_IN_SANDBOX=69 NO_ROOM=75

# heavy <limit> <command>…: the last line tells the most memory it had, the file cache included.
heavy() {
  local limit=$1
  shift
  # `9>&-`: what a step leaves running must not keep the lock of the script that sources this.
  HEAVY_MEM=$limit "$HEAVY_SH" bash -c '
    "$@"
    code=$?
    peak=$(cat "/sys/fs/cgroup$(cut -d: -f3- /proc/self/cgroup)/memory.peak" 2> /dev/null)
    echo "heavy: peak $((${peak:-0} / 1048576)) MB of '"$limit"': $*"
    exit $code' heavy "$@" 9>&-
}

# The step did not run, which says nothing about the code.
did_not_run() { [ "$1" = $NOT_IN_SANDBOX ] || [ "$1" = $NO_ROOM ]; }
