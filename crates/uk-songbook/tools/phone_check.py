"""Common checks for isolated, PIN-free phone test sessions."""
import argparse
from collections import Counter
import gzip
import json
import os
import shlex
import subprocess
import sys
import time
from urllib.error import HTTPError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen


def arguments(pictures=False):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", help="private test songbook URL")
    if pictures:
        parser.add_argument("pictures")
    parser.add_argument("--strict", action="store_true", help="require the full Cargo fixture")
    parser.add_argument("--voice-command", default=os.getenv("SOFA_VOICE_COMMAND"),
                        help="short command in the private sound session; SOFA_MIC gives the input slot")
    args = parser.parse_args()
    args.base = args.base.rstrip("/")
    address = urlsplit(args.base)
    if address.scheme != "http" or address.hostname not in ("127.0.0.1", "localhost", "::1") or address.port in (None, 8001, 4747):
        parser.error("use the private loopback test server and an explicit test port")
    return args


def wait_for(description, probe, seconds=15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        result = probe()
        if result:
            return result
        time.sleep(0.1)
    raise AssertionError(f"timed out waiting for {description}")


class Later(Exception):
    """The backend explicitly declined an unimplemented feature."""


class Check:
    def __init__(self, args):
        self.base = args.base
        self.strict = args.strict
        self.voice_command = None if self.strict else args.voice_command
        self.skipped = 0

    def skip(self, part, reason="not built in the app yet"):
        if self.strict:
            raise AssertionError(f"{part}: {reason}")
        self.skipped += 1
        print(f"SKIP {part}: {reason}", file=sys.stderr, flush=True)

    def report(self):
        print(f"Skipped checks: {self.skipped}", flush=True)

    def api(self, path, **body):
        data = json.dumps(body).encode() if body else None
        request = Request(self.base + "/api/" + path, data, {"Content-Type": "application/json"})
        try:
            with urlopen(request, timeout=30) as response:
                raw = response.read()
                if response.headers.get("Content-Encoding") == "gzip":
                    raw = gzip.decompress(raw)
                return json.loads(raw or b"null")
        except HTTPError as error:
            raw = error.read()
            if error.code in (409, 503) and raw:
                refusal = json.loads(raw)
                if refusal.get("code", refusal.get("message")) == "later":
                    raise Later(path) from error
            raise AssertionError(f"{path} {body.get('action')}: HTTP {error.code} {raw!r}") from error

    def voice(self, slot):
        if not self.voice_command:
            self.skip("voice in a microphone", "no SOFA_VOICE_COMMAND")
            return False
        if not os.getenv("UK_OWN_SOUND"):
            raise RuntimeError("run the app and voice command together under tools/own-sound.sh")
        subprocess.run(shlex.split(self.voice_command), check=True, timeout=10,
                       env=dict(os.environ, SOFA_MIC=str(slot)))
        return True

    def songs(self):
        # The catalog has no stem flag. Only the loaded song's hasTrackMix can tell us.
        songs = [row for row in self.api("library")["songs"] if self.strict or not row[7]]
        singles = [row for row in songs if not row[9]]
        duets = [row for row in songs if row[9]]
        assert singles and duets, "the private library needs a local solo and a duet"
        # Prefer the longer examples in the desktop harness, for the playback checks.
        singles.sort(key=lambda row: row[1] != "Don't Stop Me Now")
        return singles, duets

    def queue(self):
        return self.api("controls")["queue"]

    def added(self, before, song=None):
        # Real entries have their own id. Older backends may reuse an id for repeated additions.
        remaining = Counter(row["id"] for row in before)
        new = []
        for row in self.queue():
            if remaining[row["id"]]:
                remaining[row["id"]] -= 1
            else:
                new.append(row)
        assert len(new) == 1, new
        row = new[0]
        if song:
            assert (row["title"], row["artist"]) == (song[1], song[2]), row
            if row.get("songId"):
                assert row["songId"] == song[0], row
        return row

    def loaded(self, entry):
        def probe():
            state = self.api("controls")
            if (state["title"], state["artist"]) != (entry["title"], entry["artist"]):
                return None
            if self.strict or state["canPlay"]:
                return state
        return wait_for("ready to start " + entry["title"], probe)

    def start(self):
        self.api("control", action="play")
        def playing():
            state = self.api("controls")
            if state["playback"] == "playing":
                return state
        return wait_for("playing after phone Start", playing)

    def stop(self):
        self.api("control", action="skip-song")
        if not self.strict:
            wait_for("ready for another song", lambda: self.api("controls")["canLoad"])
