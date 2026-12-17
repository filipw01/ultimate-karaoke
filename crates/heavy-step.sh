# For the check scripts here, which run each of their steps through tools/heavy.sh: the lock is free between two steps, and
# the memory limit applies to each. Source it.

HEAVY_SH="$(dirname "${BASH_SOURCE[0]}")/../tools/heavy.sh"
HEAVY_SH="$(realpath "$HEAVY_SH")"
readonly HEAVY_SH NOT_IN_SANDBOX=69 NO_ROOM=75

# A step would wait for the lock that its own parent holds, forever.
refuse_to_be_wrapped() {
  local pid=$PPID command
  while [ "${pid:-0}" -gt 1 ]; do
    command=$(tr '\0' ' ' < "/proc/$pid/cmdline" 2> /dev/null)
    if [[ "$command" =~ ^[^\ ]*bash\ [^\ ]*heavy\.sh\  || "$command" =~ ^[^\ ]*flock\ .*heavy\.lock\  ]]; then
      echo "$(basename "$0") takes the heavy lock itself, step by step. Start it without tools/heavy.sh."
      exit 2
    fi
    pid=$(awk '/^PPid:/ { print $2 }' "/proc/$pid/status" 2> /dev/null)
  done
}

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
