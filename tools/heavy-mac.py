"""macOS has no systemd scopes. Sample RSS for the job's process group instead."""
import fcntl
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import time


def available_gb():
    stats = subprocess.check_output(["vm_stat"], text=True)
    size = int(re.search(r"page size of (\d+)", stats)[1])
    pages = sum(map(int, re.findall(r"Pages (?:free|inactive):\s+(\d+)", stats)))
    return size * pages // 2**30


def run():
    env = os.environ
    limit = int(env.get("HEAVY_MEM", "6G").upper().rstrip("G"))
    need = int(env.get("HEAVY_NEED_GB", limit + 4))
    if not env.get("HEAVY_HELD") and env.get("HEAVY_NO_LOCK") != "1":
        path = Path(__file__).resolve().parents[1] / "local/locks/heavy.lock"
        path.parent.mkdir(parents=True, exist_ok=True)
        lock = path.open("a")
        fcntl.flock(lock, fcntl.LOCK_EX)
    deadline = time.monotonic() + 60 * int(env.get("HEAVY_WAIT_MIN", 45))
    while available_gb() < need:
        if time.monotonic() >= deadline:
            return 75
        print(f"heavy: waiting for {need} GB available", file=sys.stderr)
        time.sleep(30)
    cmd = sys.argv[1:]
    if env.get("HEAVY_NORMAL_PRIORITY") != "1":
        cmd = ["nice", "-n", "10", *cmd]
    # Nested jobs stay in the outer group so its budget still covers them.
    outer = not env.get("HEAVY_HELD")
    with subprocess.Popen(cmd, start_new_session=outer, env=dict(env, HEAVY_HELD="1")) as job:
        if not outer:
            return job.wait()
        try:
            while job.poll() is None:
                rows = subprocess.check_output(["ps", "-axo", "pgid=,rss="], text=True)
                rss = sum(int(kb) for group, kb in map(str.split, rows.splitlines()) if int(group) == job.pid)
                if rss > limit * 2**20:
                    print(f"heavy: exceeded {limit} GB", file=sys.stderr)
                    return 137
                time.sleep(1)
            return job.returncode
        finally:
            if job.poll() is None:
                os.killpg(job.pid, signal.SIGKILL)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    sys.exit(run())
