#!/usr/bin/env python3
"""Captures during resizing (monitor 1 only) and measures, in pixels, how far video and hole are apart: desktop
showing through (pure black; the page's own colours are not) and page background inside the video's frame.
usage: gaps.py <seconds> [save-prefix]"""
import sys, time, collections
sys.argv, args = ["x", "/dev/null"], sys.argv[1:]
src = open(__file__.replace("gaps.py", "shot.py")).read().split('if sys.argv[1] == "--probe"')[0]
exec(src)
end, worst, n, hist, frames = time.time() + float(args[0]), 0, 0, collections.Counter(), 0
while time.time() < end:
    m, W, H, S, data = capture()
    n += 1
    # The window is the only thing on monitor 1. Middle row and the column 45 % into the window.
    px = lambda x, y: data[y * S + x * 4:y * S + x * 4 + 3]
    row = [px(x, 540) for x in range(1920)]
    on = [i for i, p in enumerate(row) if p != b"\0\0\0"]
    if not on: hist["no window"] += 1; continue
    a, b = on[0], on[-1]
    holes = sum(row[i] == b"\0\0\0" for i in range(a, b))
    col_x = a + int((b - a) * .62)
    col = [px(col_x, y) for y in range(1080)]
    on = [i for i, p in enumerate(col) if p != b"\0\0\0"]
    vholes = sum(col[i] == b"\0\0\0" for i in range(on[0], on[-1]))
    g = max(holes, vholes)
    hist[g] += 1
    if g > worst and len(args) > 1: open(f"{args[1]}.raw", "wb").write(data); meta = (W, H, S)
    worst = max(worst, g)
print(f"gaps: {n} captures, widest gap {worst} px, histogram {dict(sorted(hist.items(), key=str))}")
