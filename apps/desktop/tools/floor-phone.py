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


def setting(sections, page, key):
    section = next(s for s in sections if s["page"] == page)
    return next(row for row in section["rows"] if row["id"] == key)


def change(page, key, value):
    sections = api("room", action="change", page=page, id=key, value=value)
    assert setting(sections, page, key)["value"] == value


if not os.environ.get("UK_OWN_SOUND"):
    sys.exit("Run the floor check under tools/own-sound.sh")

folder = Path(sys.argv[1])
if sys.argv[2] == "restart-floor":
    # The microphones on the table, whatever place the TV shows: each is taken with the phone (src/tv/check-floor.ts)
    for step, mic, name in [("take-sessions", 2, "Ola"), ("take-workshop", 3, "Bob"), ("take-ended", 1, "Zosia")]:
        wait(step)
        if name == "Zosia":  # The evening before has ended, and its names with it
            api("singers", action="join", client="telephone9", name=name)
        api("mics", action="take", mic=mic, name=name)
    wait("sing-from-workshop")
    song, = api(f"library?v={api('state')['libraryVersion']}")["songs"]
    api("queue", action="add", songId=song[0], singers=[{"name": "Zosia", "voice": 0}], client="telephone9")
    api("control", action="load-queue", songId=api("controls")["queue"][0]["id"])
    api("control", action="play")
    wait("sung")
    for _ in range(5):
        subprocess.run(["paplay", "--device=uk_check", str(folder.parent / "voice.wav")], check=True)
    sys.exit()
wait("join")
room = api("room", action="read")
assert len(room) == 11
assert setting(room, "shortcuts", "room_pause_key")["text"] == "Esc"
for page, key in [("video", "room_effects"), ("making", "room_backups")]:
    previous = setting(room, page, key)["value"]
    change(page, key, not previous)
    change(page, key, previous)
names = ["Anna", "Bob", "Ola", "Jan"]
names = names[:{"duo": 2, "trio": 3}.get(sys.argv[2], 4)]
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
if len(names) == 2:
    change("language", "language", "Polski")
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

# "Sing it now" while the TV still shows the result
wait("sing-now")
api("control", action="load-queue", songId=api("controls")["queue"][0]["id"])
