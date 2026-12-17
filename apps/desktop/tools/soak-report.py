#!/usr/bin/env python3
"""What soak-check.sh measured: for every number its mean in each fifth of the time, its lowest, its highest, and how much it grows
in an hour. The first ten minutes are left out: everything is opened for the first time there. Usage: soak-report.py <work folder>"""
import json
import sys
from collections import Counter
from pathlib import Path

work = Path(sys.argv[1])
WARM_UP = 10


def lines(path):
    return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []


def mean(values):
    return sum(values) / len(values) if values else 0


def row(name, points, digits=0):
    points = [(x, y) for x, y in points if y is not None]
    late = [(x, y) for x, y in points if x >= WARM_UP]
    if not late:
        late = points
    if len(late) < 2:
        return
    mx, my = mean([x for x, _ in late]), mean([y for _, y in late])
    slope = 60 * sum((x - mx) * (y - my) for x, y in late) / (sum((x - mx) ** 2 for x, _ in late) or 1)
    values = [y for _, y in late]
    n = len(values)
    parts = [mean(values[n * i // 5 : max(n * i // 5 + 1, n * (i + 1) // 5)]) for i in range(5)]
    text = [f"{v:.{digits}f}" for v in (*parts, min(values), max(values))]
    print(f"{name:34}" + "".join(f"{t:>10}" for t in text) + f"{slope:>+12.{digits + 1}f}")


# The last one was taken while the app ended
samples = lines(work / "samples.jsonl")[:-1]
print(f"{'':34}{'1st fifth':>10}{'2nd':>10}{'3rd':>10}{'4th':>10}{'last':>10}{'lowest':>10}{'highest':>10}{'per hour':>12}")
names = list(dict.fromkeys(p["name"] for s in samples for p in s["programs"]))
# yt-dlp and others that are there for a moment only
names = [n for n in names if sum(any(p["name"] == n for p in s["programs"]) for s in samples) > len(samples) / 2]
for name in names:
    for key, unit, digits in (("memory_mb", "memory, MB", 0), ("own_mb", "of it its own, MB", 0), ("graphics_mb", "graphics memory, MB", 0), ("threads", "threads", 0), ("files", "open files", 0)):
        row(f"{name[:16]}: {unit}", [(s["minute"], sum(p[key] for p in s["programs"] if p["name"] == name)) for s in samples], digits)
row("all: memory, MB", [(s["minute"], sum(p["memory_mb"] for p in s["programs"])) for s in samples])
row("all: programs", [(s["minute"], len(s["programs"])) for s in samples])
cpu = [(s["minute"], sum(p["cpu_sec"] for p in s["programs"] if p["name"] in names)) for s in samples]
row("all: processor, cores", [(b[0], max(0, (b[1] - a[1]) / (b[0] - a[0]) / 60)) for a, b in zip(cpu, cpu[1:])], 2)
row("computer: load", [(s["minute"], s.get("load")) for s in samples], 1)
row("computer: free memory, MB", [(s["minute"], s["available_mb"]) for s in samples])

minutes = [json.loads(p.read_text()) for p in sorted((work / "run/check").glob("minute-*.json"))]
inside = [m for m in minutes if "djWindow" in m]
row("DJ's window: frames/s", [(m["minute"], m["djWindow"]["fps"]) for m in inside], 1)
row("DJ's window: longest frame, ms", [(m["minute"], m["djWindow"]["frameMs"]["max"]) for m in inside], 1)
for window in ("beamer1", "beamer2"):
    row(f"{window}: canvas frames/s", [(m["minute"], d["fps"]) for m in inside for d in m["displays"] if window in d["window"].lower() and d["frames"] > 30], 1)
    row(f"{window}: drawing, ms", [(m["minute"], d["drawMs"]["mean"]) for m in inside for d in m["displays"] if window in d["window"].lower() and d["frames"] > 30], 2)
playing = [m for m in inside if m["state"] == "Playing"]
row("song's clock ahead of sound, ms", [(m["minute"], m["drift"]["clockMs"]) for m in playing], 1)
row("picture ahead of sound, ms", [(m["minute"], m["drift"]["pictureMs"]) for m in playing], 1)
row("page: elements", [(m["minute"], m["pageElements"]) for m in inside])
pictures = Counter()
for m in inside:
    for v in m["video"]:
        for key in ("received", "shown", "discarded"):
            pictures[key] += v[key]
print(f"video pictures: {dict(pictures)}")
# A build next door, or the app itself?
for m in inside:
    slowest = min([m["djWindow"]["fps"], *(d["fps"] for d in m["displays"] if d["frames"] > 30)])
    if slowest < 55 or m["djWindow"]["frameMs"]["max"] > 100:
        near = min(samples, key=lambda s: abs(s["minute"] - m["minute"]))
        print(f"  minute {m['minute']}: {slowest} frames/s, longest {m['djWindow']['frameMs']['max']} ms; load {near.get('load')}, {near['available_mb']} MB free")
gaps = {}
for s in samples:
    for node, count in (s["gaps"] or {}).items():
        gaps.setdefault(node, []).append(count)
print("PipeWire's late counts, first → last:", {node: f"{c[0]} → {c[-1]}" for node, c in gaps.items()})

check = work / "run/check/check.json"
if check.exists():
    report = json.loads(check.read_text())
    sung = report.get("sung", [])
    print(f"{report.get('minutes')} minutes, {len(sung)} songs: {dict(Counter(s['way'] for s in sung))}, {dict(Counter(s['where'] for s in sung))}")
    row("song's clock against the core's, ms", [(s["minute"], s["driftMs"]) for s in sung if "driftMs" in s], 1)
    drawn = report.get("drawn", [])
    print(f"frames of the displays during songs: {sum(d['frames'] for d in drawn)}, later than 50 ms: {sum(d['slow'] for d in drawn)}")
    for title in sorted({s["song"] for s in sung}):
        row(f"loading {title}, ms", [(s["minute"], s["loadMs"]) for s in sung if s["song"] == title])
        print("   sung whole:", dict(Counter(", ".join(s.get("scores") or []) for s in sung if s["song"] == title and s["way"] == "whole" and s["where"] == "displays")))
    print("PROBLEMS:" if report["problems"] else "no problems", *report["problems"], sep="\n  ")
log = work / "run/app.log"
if log.exists():
    marked = Counter(line.split("] ", 1)[-1][:160] for line in log.read_text(errors="replace").splitlines() if any(w in line for w in ("WARN", "ERROR", "drop-out", "CRITICAL", "panicked")))
    print("warnings in the app's log:", *(f"  {n}× {line}" for line, n in marked.most_common(25)), sep="\n")
