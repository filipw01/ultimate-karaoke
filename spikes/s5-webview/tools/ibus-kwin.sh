#!/usr/bin/env bash
# KWin starts this as its input method: IBus as the Wayland input method, as KDE's "IBus Wayland" does.
exec /usr/libexec/ibus-ui-gtk3 --enable-wayland-im --exec-daemon --daemon-args "--xim --panel disable"
