#!/usr/bin/env python3
"""Invented songs for the self-check of an evening: forty with a short tone, three of them duets, and one whose audio is
missing. Usage: tools/evening-songs.py <empty folder> [--sofa | --also N]. `--also`: N more, each with a cover, no two
of the same name"""

import math
import os
import struct
import subprocess
import sys
import wave
from pathlib import Path

NOTES = ": 0 4 5 One \n: 6 4 7 two\n- 14\n: 16 4 5 Three \n: 22 6 3 four\n"


def tone(path: Path, seconds: float = 2.0, rate: int = 8000) -> None:
    with wave.open(str(path), "wb") as file:
        file.setparams((1, 2, rate, 0, "NONE", ""))
        file.writeframes(b"".join(struct.pack("<h", int(3000 * math.sin(2 * math.pi * 220 * i / rate))) for i in range(int(seconds * rate))))


def song(root: Path, artist: str, title: str, duet: bool = False, audio: bool = True, seconds: float = 2.0, stems: bool = False,
         language: str = "English", more: str = "") -> None:
    folder = root / f"{artist} - {title}"
    folder.mkdir(parents=True)
    if audio:
        tone(folder / "song.wav", seconds)
    tracks = ""
    if stems:
        tone(folder / "vocals.wav", seconds, rate=16000)
        tone(folder / "backing.wav", seconds)
        tracks = "#VOCALS:vocals.wav\n#INSTRUMENTAL:backing.wav\n"
    voices, notes = ("#P1:Ada\n#P2:Ben\n", f"P1\n{NOTES}P2\n: 0 4 9 La \n: 6 4 9 la\n") if duet else ("", NOTES)
    (folder / "song.txt").write_text(
        f"#ARTIST:{artist}\n#TITLE:{title}\n#LANGUAGE:{language}\n{more}{voices}{tracks}#MP3:song.wav\n#BPM:240\n#GAP:100\n{notes}E\n", encoding="utf-8")


root = Path(sys.argv[1])
if root.exists() and any(root.iterdir()):
    sys.exit(f"{root} is not empty")
if sys.argv[2:] == ["--sofa"]:
    song(root, "Queen", "Don't Stop Me Now", seconds=40, more="#GENRE:Rock, Pop\n#YEAR:1978\n")
    song(root, "Łona & Webber", "Nie pytaj nas", duet=True, seconds=40, stems=True, language="Polish, English", more="#GENRE:Hip-Hop\n#YEAR:2003\n")
    song(root, "ABBA", "Waterloo", language="english; Swedish", more="#GENRE:pop\n#YEAR:1974\n")
    song(root, "Toto", "Africa")
    sys.exit(0)
for number in range(1, 38):
    # The first one is sung, paused and stopped
    song(root, f"Evening {number:02}", f"Party song {number:02}", seconds=40 if number == 1 else 2)
for number in range(1, 4):
    song(root, f"Two voices {number}", f"Duet number {number}", duet=True)
song(root, "Silent", "No audio here", audio=False)
if sys.argv[2:3] == ["--also"]:
    cover = root.parent / "cover.jpg"
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "gradients=size=600x600:nb_colors=3:c0=0xff9a3c:c1=0xc2185b:c2=0x283593", "-frames:v", "1", cover], check=True)
    first = ["Neon", "Paper", "Silver", "Midnight", "Winter", "Golden", "Broken", "Quiet", "Electric", "Distant", "Żółty", "Łagodny"]
    second = ["River", "Lantern", "Umbrella", "Harbour", "Window", "Orchard", "Tram", "Garden", "Signal", "Letter"]
    for number in range(int(sys.argv[3])):
        title = f"{first[number % 12]} {second[number // 12 % 10]} {number // 120 + 1}"
        artist = f"The {second[number % 10]}s"
        folder = root / f"{artist} - {title}"
        folder.mkdir()
        os.link(cover, folder / "cover.jpg")
        (folder / "song.txt").write_text(
            f"#ARTIST:{artist}\n#TITLE:{title}\n#LANGUAGE:{['English', 'Polish', 'Spanish'][number % 3]}\n#GENRE:{['Pop', 'Rock'][number % 2]}\n#YEAR:{1970 + number % 55}\n"
            f"#COVER:cover.jpg\n#MP3:song.wav\n#BPM:240\n#GAP:100\n{NOTES}E\n", encoding="utf-8")
