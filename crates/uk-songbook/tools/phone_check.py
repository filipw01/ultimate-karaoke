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
    parser.add_argument("--no-skips", action="store_true", help="against the real app: every part must run")
    parser.add_argument("--language", help="the phone page's language, e.g. pl")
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


class Rejected(AssertionError):
    """An action conflicted with the current state."""


class Later(Exception):
    """The backend explicitly declined an unimplemented feature."""


class Check:
    def __init__(self, args):
        self.base = args.base
        self.strict = args.strict
        self.no_skips = args.strict or args.no_skips
        self.language = args.language
        self.voice_command = None if self.strict else args.voice_command
        self.skipped = 0

    def skip(self, part, reason="not built in the app yet"):
        if self.no_skips:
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
                if error.code == 409:
                    raise Rejected(f"{path}: {refusal}") from error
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

    @staticmethod
    def current(state, entry):
        # /controls exposes artist and title on stage, and entry ids only in the queue.
        return (state["title"], state["artist"]) == (entry["title"], entry["artist"])

    @staticmethod
    def active(state):
        return state["playback"] in ("countdown", "playing")

    def needs_load(self, entry):
        state = self.api("controls")
        if self.active(state):
            assert self.current(state, entry), ("another song is running", state["title"], entry)
            return False
        # A load in progress can remove the queue row before the title appears.
        return any(row["id"] == entry["id"] for row in state["queue"])

    def load(self, entry):
        try:
            self.api("control", action="load-queue", songId=entry["id"])
        except Rejected:
            if self.needs_load(entry):
                raise

    def loaded(self, entry):
        def probe():
            state = self.api("controls")
            if self.current(state, entry) and (self.active(state) or
                    (state["canPlay"] and state["playback"] in ("loaded", "preview"))):
                return state
        return wait_for("ready or running " + entry["title"], probe)

    def start(self, entry):
        # Re-read after the microphone check. Heard can trigger the countdown at any time.
        state = self.loaded(entry)
        if not self.active(state):
            try:
                self.api("control", action="play")
            except Rejected:
                # The TV may have started between GET and POST. Only accept that exact race.
                state = self.api("controls")
                if not (self.current(state, entry) and self.active(state)):
                    raise

        def playing():
            state = self.api("controls")
            assert self.current(state, entry), ("stage changed before playback", entry, state["title"])
            return state if state["playback"] == "playing" else None
        return wait_for("playing " + entry["title"], playing)

    def stop(self, entry):
        state = self.api("controls")
        if not self.current(state, entry) or not self.active(state):
            return
        try:
            self.api("control", action="skip-song")
        except Rejected:
            state = self.api("controls")
            if self.current(state, entry) and self.active(state):
                raise
        def ended():
            state = self.api("controls")
            return not self.current(state, entry) or state["canLoad"]
        wait_for("end of " + entry["title"], ended)

    def between_songs(self):
        state = self.api("controls")
        return not self.active(state) and state["playback"] != "paused"
