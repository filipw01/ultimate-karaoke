#!/usr/bin/env python3
"""Invented songs for the Creator's self-check: `library/` with finished charts and drafts, `other-data/` as the data folder
of another engine with three projects, and beside them `new-songs/`
with short tones whose names tell tools/fake-engine where to fail. Usage: tools/creator-songs.py <empty folder>"""

import json
import math
import struct
import sys
import wave
from pathlib import Path

STEPS = ["separate", "lyrics", "tempo", "pitch", "align", "notes", "write"]


def tone(path: Path, seconds: float = 2.0, rate: int = 8000) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as file:
        file.setparams((1, 2, rate, 0, "NONE", ""))
        samples = (int(3000 * math.sin(2 * math.pi * 220 * i / rate)) for i in range(int(seconds * rate)))
        file.writeframes(b"".join(struct.pack("<h", s) for s in samples))


def chart(folder: Path, artist: str, title: str, draft: bool) -> None:
    name = f"{artist} - {title}"
    tone(folder / name / f"{name}.wav")
    tags = "#TAGS:Draft\n" if draft else ""
    notes = ": 0 4 5 One \n: 6 4 7 two\n- 14\n: 16 4 5 Three \n: 22 6 3 four\n"
    if artist == "Library 1":
        tags += "#P1:Freddie Mercury\n#P2:David Bowie\n"
        notes = "P1\n" + notes + "P2\n" + notes.replace("4 5", "4 9")
    (folder / name / f"{name}.txt").write_text(
        f"#ARTIST:{artist}\n#TITLE:{title}\n#LANGUAGE:English\n{tags}#AUDIO:{name}.wav\n#MP3:{name}.wav\n#BPM:240\n#GAP:100\n"
        f"{notes}E\n", encoding="utf-8")


root = Path(sys.argv[1])
if root.exists() and any(root.iterdir()):
    sys.exit(f"{root} is not empty")
for number, (title, draft) in enumerate([("Finished", False), ("Finished Again", False), ("Old Draft", True), ("Second Draft", True)]):
    chart(root / "library", f"Library {number + 1}", title, draft)
for step in STEPS:
    tone(root / "new-songs" / f"Trouble - This one fails at {step}.wav")
tone(root / "new-songs" / "nameless.wav")
for number in range(12):
    tone(root / "new-songs" / f"Invented {number + 1:02} - Song that works.wav")


def project(id: str, title: str, **more) -> None:
    other = root / "other-data"
    for name in ("original", "vocals", "instrumental"):
        tone(other / "uploads" / id / f"{name}.wav")
    audio = {f"{key}_audio": str(other / "uploads" / id / f"{name}.wav")
             for key, name in (("original", "original"), ("vocal", "vocals"), ("instrumental", "instrumental"))}
    session = {"id": id, "artist": "Other Data", "title": title, "language": "en", "created_at": 1_760_000_000, "status": "vocals_extracted",
               "original_filename": f"{title}.wav", **audio, **more}
    (other / "sessions").mkdir(parents=True, exist_ok=True)
    (other / "sessions" / f"{id}.json").write_text(json.dumps(session), encoding="utf-8")


CHART = "#ARTIST:Other Data\n#TITLE:Never Saved\n#LANGUAGE:English\n#TAGS:Draft\n#BPM:240\n#GAP:100\n: 0 4 5 One \n: 6 4 7 two\nE\n"
project("0ld00001", "Never Saved", status="completed", result={"ultrastar_content": CHART, "txt_file": "0ld00001.txt"})
(root / "other-data" / "downloads").mkdir()
(root / "other-data" / "downloads" / "0ld00001.txt").write_text(CHART, encoding="utf-8")
project("0ld00002", "Left Halfway")
(root / "other-data" / "sessions" / "0ld00003.json").write_text("{", encoding="utf-8")
tone(root / "last-song" / "Last - The engine dies.wav")
