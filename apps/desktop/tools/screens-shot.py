#!/usr/bin/env python3
"""A picture of all screens of the invisible session (tools/nested.sh). usage: screens-shot.py out.png"""
import os, struct, sys, zlib
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

# Never of the real desktop
assert os.environ.get("WAYLAND_DISPLAY") == "wayland-uk", "only inside tools/nested.sh"

read, write = os.pipe()
files = Gio.UnixFDList.new()
handle = files.append(write)
os.close(write)
options = {"native-resolution": GLib.Variant("b", True), "include-cursor": GLib.Variant("b", False)}
answer, _ = Gio.bus_get_sync(Gio.BusType.SESSION).call_with_unix_fd_list_sync(
    "org.kde.KWin", "/org/kde/KWin/ScreenShot2", "org.kde.KWin.ScreenShot2", "CaptureWorkspace",
    GLib.Variant("(a{sv}h)", (options, handle)), GLib.VariantType("(a{sv})"), 0, 5000, files, None)
files = None
about = answer.unpack()[0]
width, height, stride = about["width"], about["height"], about["stride"]
with os.fdopen(read, "rb") as pipe:
    data = pipe.read(stride * height)

rows = bytearray()
for y in range(height):
    row = bytearray(data[y * stride:y * stride + width * 4])
    if about["format"] < 16:  # QImage: 4-6 are BGRA in memory, 16-18 RGBA
        row[0::4], row[2::4] = row[2::4], row[0::4]
    row[3::4] = b"\xff" * width
    rows += b"\0" + row
part = lambda kind, body: struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
with open(sys.argv[1], "wb") as out:
    out.write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)) + part(b"IDAT", zlib.compress(bytes(rows), 1)) + part(b"IEND", b""))
