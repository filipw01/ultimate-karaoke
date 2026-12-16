#!/usr/bin/env python3
"""Screenshot of the nested KWin's whole workspace. usage: shot.py out.png"""
import os, sys, struct, zlib
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

assert os.environ.get("WAYLAND_DISPLAY") == "nested", "only inside bench/nested.sh"
bus = Gio.bus_get_sync(Gio.BusType.SESSION)

def capture():
    r, w = os.pipe()
    fds = Gio.UnixFDList.new()
    i = fds.append(w)
    os.close(w)
    opts = {"native-resolution": GLib.Variant("b", True), "include-cursor": GLib.Variant("b", False)}
    res, _ = bus.call_with_unix_fd_list_sync("org.kde.KWin", "/org/kde/KWin/ScreenShot2", "org.kde.KWin.ScreenShot2", "CaptureWorkspace",
        GLib.Variant("(a{sv}h)", (opts, i)), GLib.VariantType("(a{sv})"), 0, 5000, fds, None)
    fds = None
    m = res.unpack()[0]
    W, H, S = m["width"], m["height"], m["stride"]
    data = b""
    while len(data) < S * H:
        b = os.read(r, 1 << 20)
        if not b: break
        data += b
    return m, W, H, S, data

if sys.argv[1] == "--probe":
    # Flicker test on the two full-screen displays (monitors 2 and 3): in every capture the page's button and the
    # video's first stripe (red) must both be there.
    # Usage: --probe <seconds>; ends before the app does.
    import time
    end, seen, got = time.time() + float(sys.argv[2]), [], 0
    while time.time() < end:
        m, W, H, S, data = capture()
        got += 1
        px = lambda x, y: tuple(data[y * S + x * 4 + i] for i in ((0, 1, 2) if m["format"] >= 16 else (2, 1, 0)))
        for d in (1, 2):
            b, v = px(d * 1920 + 1894, 1038), px(d * 1920 + 15, 540)
            web = (b[2] > 200 and b[0] < 100) or (b[0] > 200 and b[2] > 100 and b[1] < 100)
            if not (web and v[0] > 200 and v[1] < 80): print("  odd pixel: display", d, "button", b, "video", v)
            seen.append((web, v[0] > 200 and v[1] < 80))
    c = {k: seen.count(k) for k in ((True, True), (False, True), (True, False), (False, False))}
    print(f"probe: {got} captures x 2 displays: both {c[True, True]}, web content missing {c[False, True]}, video missing {c[True, False]}, both missing {c[False, False]}")
    sys.exit()

m, W, H, S, data = capture()
rows = bytearray()
for y in range(H):
    row = bytearray(data[y * S:y * S + W * 4])
    if m["format"] < 16:  # QImage: 4-6 are BGRA in memory, 16-18 RGBA
        row[0::4], row[2::4] = row[2::4], row[0::4]
    row[3::4] = b"\xff" * W
    rows += b"\0" + row
c = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + c(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0)) + c(b"IDAT", zlib.compress(bytes(rows), 1)) + c(b"IEND", b""))
print("shot", W, H, "format", m.get("format"))
