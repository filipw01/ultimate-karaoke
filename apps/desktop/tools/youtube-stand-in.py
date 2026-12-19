#!/usr/bin/env python3
"""YouTube on this computer, for checks that run for hours: every video is the one file of the folder.
    youtube-stand-in.py <folder> [minutes an address is valid]
The folder holds video.mp4 (picture only) and audio.m4a; a program `yt-dlp` is made in it, to be put first on PATH. It writes a
line to lookups.log for every lookup. Serves until it is stopped."""
import json
import re
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

folder = Path(sys.argv[1]).resolve()
minutes = float(sys.argv[2]) if len(sys.argv) > 2 else 360


class Streams(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        name = self.path.partition("?")[0].strip("/")
        if name == "lookup":
            with open(folder / "lookups.log", "a") as log:
                log.write(f"{time.strftime('%H:%M:%S')} {self.path}\n")
            return self.answer(200, json.dumps(lookup(self.server.server_port)).encode())
        if name not in ("video.mp4", "audio.m4a"):
            return self.answer(404, b"")
        # As YouTube does with an address that is too old
        if int(re.search(r"expire=(\d+)", self.path)[1]) < time.time():
            return self.answer(403, b"")
        data = (folder / name).read_bytes()
        asked = re.match(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        if not asked:
            return self.answer(200, data)
        first, last = int(asked[1]), min(int(asked[2] or len(data)), len(data) - 1)
        if first >= len(data):
            return self.answer(416, b"")
        self.answer(206, data[first : last + 1], {"Content-Range": f"bytes {first}-{last}/{len(data)}"})

    def answer(self, status, body, headers={}):
        self.send_response(status)
        for name, value in {"Content-Length": len(body), **headers}.items():
            self.send_header(name, str(value))
        self.end_headers()
        try:
            self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError):
            self.close_connection = True

    def log_message(self, *_):
        pass


def lookup(port):
    url = lambda name: f"http://127.0.0.1:{port}/{name}?expire={int(time.time() + minutes * 60)}"
    stream = lambda name, **more: {"format_id": name, "url": url(name), "protocol": "http", "http_headers": {}, **more}
    return {"formats": [stream("audio.m4a", vcodec="none", acodec="mp4a.40.2", tbr=128),
                        # The same one: the preview takes nothing higher than 360
                        *(stream("video.mp4", vcodec="avc1.64001f", acodec="none", height=height, tbr=2500) for height in (360, 720))]}


server = ThreadingHTTPServer(("127.0.0.1", 0), Streams)
server.daemon_threads = True
program = folder / "yt-dlp"
program.write_text(f'''#!/bin/sh
case "$*" in *--version*) echo 2026.12.01+stand-in;; *) exec curl -s "http://127.0.0.1:{server.server_port}/lookup?$$";; esac
''')
program.chmod(0o755)
server.serve_forever()
