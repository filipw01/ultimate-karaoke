#!/usr/bin/env python3
"""A capture through GNOME Shell, clicks through mutter's RemoteDesktop, another capture. usage: look.py <out> x,y…"""
import os, sys, time
import dbus
b = dbus.SessionBus(); out = os.path.abspath(sys.argv[1])
# Shell only takes captures for GNOME's own tool; this bus is ours alone.
for n in ("org.gnome.SettingsDaemon.MediaKeys", "org.freedesktop.impl.portal.desktop.gnome", "org.freedesktop.impl.portal.desktop.gtk", "org.gnome.Screenshot"): b.request_name(n)
def shot(n):
    print("shot", b.call_blocking("org.gnome.Shell.Screenshot", "/org/gnome/Shell/Screenshot", "org.gnome.Shell.Screenshot", "Screenshot", "bbs", (True, False, f"{out}-{n}.png")), flush=True)
# The overview GNOME starts in hides windows.
b.get_object("org.gnome.Shell", "/org/gnome/Shell").Set("org.gnome.Shell", "OverviewActive", False, dbus_interface="org.freedesktop.DBus.Properties"); time.sleep(1.5)
steps = [c for c in sys.argv[2:] if ":" in c]; sys.argv[2:] = [c for c in sys.argv[2:] if ":" not in c]
for s in steps:   # step:seconds after it, from the app's own messages (--resize)
    n, after = s.split(":"); t = time.time()
    while f"step: {n}\n" not in open(out + ".log").read() and time.time() - t < 40: time.sleep(0.05)
    time.sleep(float(after)); shot(n)
if not steps: shot(1)
if sys.argv[2:]:
    R = "org.gnome.Mutter.RemoteDesktop"
    s = b.get_object(R, b.get_object(R, "/org/gnome/Mutter/RemoteDesktop").CreateSession(dbus_interface=R))
    i = dbus.Interface(s, R + ".Session"); i.Start(); time.sleep(0.5)
    # Small steps: mutter stops a long one at the edge of the monitor it starts on. Once to the bottom left (the top left
    # corner opens the overview), then give the clicks from left to right: going back it stuck at a monitor's edge.
    for d in ((0.0, 20.0), (-40.0, 0.0)):
        for _ in range(200): i.NotifyPointerMotionRelative(*d); time.sleep(0.002)
    px, py = 0, 1079
    for c in sys.argv[2:]:
        x, y = map(float, c.split(","))
        for _ in range(200): i.NotifyPointerMotionRelative((x - px) / 200, (y - py) / 200); time.sleep(0.002)
        px, py = x, y
        time.sleep(0.2)
        for p in (True, False): i.NotifyPointerButton(dbus.Int32(0x110), p); time.sleep(0.1)
        print("click", x, y, flush=True)
    shot(2); i.Stop()
