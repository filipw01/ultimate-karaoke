"""A phone on the private floor check. The TV signals when to join and when to speak."""
import gzip
import json
import os
import subprocess
import sys
import time
from pathlib import Path
from urllib.request import Request, urlopen


def api(path, **body):
    data = json.dumps(body).encode() if body else None
    request = Request("http://127.0.0.1:18975/api/" + path, data, {"Content-Type": "application/json"})
    with urlopen(request, timeout=5) as response:
        raw = response.read()
        if response.headers.get("Content-Encoding") == "gzip":
            raw = gzip.decompress(raw)
        return json.loads(raw or b"null")


def wait(step):
    for _ in range(500):
        if (folder / f"{step}.json").exists():
            return
        time.sleep(0.1)
    sys.exit(f"TV did not signal {step}")


if not os.environ.get("UK_OWN_SOUND"):
    sys.exit("Run the floor check under tools/own-sound.sh")

folder = Path(sys.argv[1])
wait("join")
names = ["Anna", "Bob", "Ola", "Jan"]
if sys.argv[2:] == ["duo"]:
    names = names[:2]
for index, name in enumerate(names):
    if index < 2:
        api("singers", action="join", client=f"telephone{index}", name=name)
    else:
        api("singers", action="add", name=name)
state = api("state")
mic = state["mics"][0]
assert (mic["name"], mic["color"], mic["mark"]) == ("Sky", "violet", "striped"), mic
assert state["difficulty"] == "Medium", state["difficulty"]
api("singers", action="difficulty", name="Bob", difficulty="Hard")
version = state["libraryVersion"]
song, = api(f"library?v={version}")["songs"]
api("queue", action="add", songId=song[0], singers=[{"name": name, "voice": i % 2} for i, name in enumerate(names)], client="telephone0")
wait("speak")
subprocess.run(["paplay", "--device=uk_check", str(folder.parent / "voice.wav")], check=True)

# The browser scenarios skip songs. This session actually sings one through to the result.
for _ in range(450):
    tonight = api("tonight")
    if tonight["songs"]:
        break
    time.sleep(0.1)
(folder / "tonight.json").write_text(json.dumps(tonight, indent=2))
performance, = tonight["songs"]
assert performance["songId"] == song[0], performance
heard, = performance["singers"]
assert heard["name"] == "Anna" and heard["voice"] == 0 and heard["score"] > 0, heard
assert tonight["singers"][0]["score"] == heard["score"], tonight
