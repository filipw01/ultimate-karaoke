"""The phone and the eight voices of CHECK_PART=eight (src/tv/check-eight.ts). The TV signals when."""
import gzip
import json
import os
import subprocess
import sys
import time
from pathlib import Path
from urllib.request import Request, urlopen

NAMES = ["Anna", "Bob", "Ola", "Jan", "Aleksandra-Wiktoria", "Zosia", "Maksymilian", "Kuba"]
if not os.environ.get("UK_OWN_SOUND"):
    sys.exit("Run this check under tools/own-sound.sh")
folder = Path(sys.argv[1])


def api(path, **body):
    data = json.dumps(body).encode() if body else None
    with urlopen(Request("http://127.0.0.1:18975/api/" + path, data, {"Content-Type": "application/json"}), timeout=5) as response:
        raw = response.read()
        return json.loads((gzip.decompress(raw) if response.headers.get("Content-Encoding") == "gzip" else raw) or b"null")


def wait(step):
    for _ in range(900):
        if (folder / f"{step}.json").exists():
            return
        time.sleep(0.1)
    sys.exit(f"TV did not signal {step}")


def sing(seconds, hertz):
    """All at once, each into their own microphone: `seconds(i)` long, at `hertz(i)`."""
    voices = []
    for i in range(8):
        voice = folder.parent / f"voice-{seconds(i)}-{hertz(i)}.wav"
        if not voice.exists():
            subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", f"sine=frequency={hertz(i)}:duration={seconds(i)}", "-ar", "48000", str(voice)], check=True)
        voices.append(subprocess.Popen(["paplay", f"--device=uk_check{i + 1 if i else ''}", str(voice)]))
    if any(voice.wait() for voice in voices):
        sys.exit("a voice was not played")


wait("join")
for index, name in enumerate(NAMES):
    api("singers", action="add", name=name)
song, = api(f"library?v={api('state')['libraryVersion']}")["songs"]
api("queue", action="add", songId=song[0], singers=[{"name": name, "voice": int(i > 4)} for i, name in enumerate(NAMES)], client="telephone0")
wait("speak")
# The microphones know the quiet room by then
time.sleep(4)
# One pitch in every microphone is the TV, and nobody is held (uk-audio, mics/voice.rs)
sing(lambda i: 3, lambda i: round(160 * 2 ** ((7 - i) / 8)))
wait("sing")
# An E is in every line of the song (song-check-song.py)
sing(lambda i: 14 - i, lambda i: 330)
