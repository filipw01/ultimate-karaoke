#!/bin/sh
# Announces a link that has its process id in it, and stays until it is killed.
echo "$$ $*" >> "$(dirname "$0")/calls"
echo "2026-10-07T11:43:18Z ERR something cloudflared complains about" >&2
echo "2026-10-07T11:43:20Z INF |  https://lamp-$$.trycloudflare.com  |" >&2
exec sleep 60
