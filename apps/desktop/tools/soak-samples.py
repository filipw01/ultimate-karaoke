#!/usr/bin/env python3
"""Measures the app of soak-check.sh from outside once a minute, with all programs it started: one JSON line each in
samples.jsonl. Ends with the app, with code 1 if one of its programs outlives it. Usage: soak-samples.py <work folder>"""
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

work = Path(sys.argv[1])
PROC = Path("/proc")


def read(path):
    try:
        return path.read_text()
    except OSError:
        return ""


def app():
    for pid in filter(str.isdigit, os.listdir(PROC)):
        words = read(PROC / pid / "cmdline").split("\0")
        if words[0].endswith("ultimate-karaoke") and f"{work}/run/data" in words:
            return int(pid)


def family(root):
    """The app and all it started, by what they are called."""
    parents = {}
    for pid in filter(str.isdigit, os.listdir(PROC)):
        stat = read(PROC / pid / "stat")
        if stat:
            parents[int(pid)] = int(stat.rpartition(")")[2].split()[1])
    found, new = [root], [root]
    while new:
        new = [pid for pid, parent in parents.items() if parent in new]
        found += new
    return found


def number(text, name):
    match = re.search(rf"^{name}:\s+(\d+)", text, re.M)
    return int(match[1]) if match else 0


def measure(pid):
    rollup, status = read(PROC / str(pid) / "smaps_rollup"), read(PROC / str(pid) / "status")
    ticks = read(PROC / str(pid) / "stat").rpartition(")")[2].split()
    clients = {}
    folder = PROC / str(pid) / "fdinfo"
    fds = os.listdir(folder) if folder.exists() else []
    for fd in fds:
        text = read(folder / fd)
        client = re.search(r"^drm-client-id:\s+(\d+)", text, re.M)
        if client:
            clients[client[1]] = number(text, "drm-total-vram") + number(text, "drm-total-gtt") or number(text, "drm-memory-vram") + number(text, "drm-memory-gtt")
    return {
        "name": read(PROC / str(pid) / "comm").strip(), "threads": number(status, "Threads"), "files": len(fds),
        # What is swapped out counts: this computer has little memory
        "memory_mb": (number(rollup, "Pss") + number(rollup, "SwapPss")) / 1024,
        "own_mb": (number(rollup, "Pss_Anon") + number(rollup, "SwapPss")) / 1024,
        "graphics_mb": sum(clients.values()) / 1024, "cpu_sec": (int(ticks[11]) + int(ticks[12])) / os.sysconf("SC_CLK_TCK"),
    }


def sound_gaps():
    """PipeWire counts for each stream how often it was late."""
    try:
        text = subprocess.run(["pw-top", "-b", "-n", "2"], capture_output=True, text=True, timeout=15).stdout
    except (OSError, subprocess.TimeoutExpired):
        return None
    gaps = {}
    for line in text.splitlines():
        words = line.split()
        if len(words) > 9 and re.search(r"ultimate|uk_check|mpv|uk-", line, re.I):
            gaps[words[-1]] = int(words[8]) if words[8].isdigit() else words[8]
    return gaps


end = time.time() + 120
while not (root := app()):
    if time.time() > end:
        sys.exit("the app did not start")
    time.sleep(0.5)
start, everyone = time.time(), set()
with open(work / "samples.jsonl", "w") as file:
    while (PROC / str(root)).exists():
        pids = family(root)
        everyone |= {(pid, read(PROC / str(pid) / "comm")) for pid in pids}
        memory = number(read(PROC / "meminfo"), "MemAvailable") / 1024
        line = {"minute": round((time.time() - start) / 60, 2), "available_mb": round(memory), "load": os.getloadavg()[0], "gaps": sound_gaps(), "programs": [measure(pid) for pid in pids]}
        file.write(json.dumps(line) + "\n")
        file.flush()
        while time.time() < start + line["minute"] * 60 + 60 and (PROC / str(root)).exists():
            time.sleep(0.5)
            # Between two looks as well: yt-dlp runs for a moment only
            everyone |= {(pid, read(PROC / str(pid) / "comm")) for pid in family(root)} if int(time.time()) % 5 == 0 else set()
time.sleep(3)
left = [f"{pid} {name.strip()}" for pid, name in everyone if name and read(PROC / str(pid) / "comm") == name]
print(f"programs it started: {len(everyone) - 1}, still there: {left or 'none'}")
sys.exit(bool(left))
