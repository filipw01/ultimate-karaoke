#!/usr/bin/env python3
"""The songs for tools/song-check.sh and tools/soak-check.sh: a generated voice sings the notes, a little flat, with a video whose
picture moves. Needs ffmpeg. Usage:
    song-check-song.py <folder for it> [--title T] [--seconds N] [--no-video] [--cover] [--look bright|dark] [--youtube <folder for its two streams>]"""
import argparse
import math
import struct
import subprocess
import wave
from pathlib import Path

BPM, GAP_MS, RATE = 150, 2000, 48000
#        start, length, pitch; again every ROUND_BEATS, which are 16 seconds
LINES = [[(0, 6, 0), (8, 6, 2), (16, 6, 4), (24, 6, 5)], [(36, 6, 7), (44, 6, 5), (52, 6, 4), (60, 6, 2)],
         [(72, 8, 0), (84, 8, 4), (96, 8, 7), (108, 8, 12)], [(124, 6, 7), (132, 6, 4), (140, 10, 0)]]
ROUND_BEATS = 160

wanted = argparse.ArgumentParser()
wanted.add_argument("folder", type=Path)
wanted.add_argument("--title", default="Twenty seconds")
wanted.add_argument("--seconds", type=int, default=20)
wanted.add_argument("--no-video", action="store_true")
wanted.add_argument("--cover", action="store_true")
wanted.add_argument("--look", choices=["bright", "dark"])
wanted.add_argument("--youtube", type=Path)
wanted = wanted.parse_args()
folder, rounds = wanted.folder, (wanted.seconds - 4) // 16
seconds = rounds * 16 + 4
folder.mkdir(parents=True)


def beats_sec(beats):
    # A beat of the file is a quarter of one of BPM
    return beats * 60 / BPM / 4


once = [0.0] * (RATE * 16)
for start, length, pitch in (note for line in LINES for note in line):
    first, last = int(beats_sec(start) * RATE), int(beats_sec(start + length) * RATE)
    hz = 440 * 2 ** ((60 + pitch - 0.3 - 69) / 12)
    for i in range(first, last):
        t, fade = (i - first) / RATE, min((i - first) / 480, (last - i) / 480, 1)
        once[i] = 0.3 * fade * sum(a * math.sin(math.tau * hz * h * t) for a, h in ((0.5, 1), (0.3, 2), (0.2, 3)))
once = b"".join(struct.pack("<h", int(32000 * s)) for s in once)
silence = lambda ms: bytes(2 * RATE * ms // 1000)
voice = folder / "voice.wav"
with wave.open(str(voice), "wb") as file:
    file.setparams((1, 2, RATE, 0, "NONE", ""))
    file.writeframes(silence(GAP_MS) + once * rounds + silence(4000 - GAP_MS))

ffmpeg = ["ffmpeg", "-v", "error", "-y"]
LOOKS = {"bright": "white:c1=0xffef8a:c2=0x94dcff:c3=white", "dark": "0x160a06:c1=0x0a1a30:c2=0x0d2616:c3=0x1a1606"}
source = f"gradients=size=1280x720:nb_colors=4:speed=0.02:c0={LOOKS[wanted.look]}" if wanted.look else "testsrc2=size=1280x720"
picture = ["-f", "lavfi", "-i", f"{source}:rate=30:duration={seconds}", "-pix_fmt", "yuv420p", "-preset", "veryfast",
           "-movflags", "+faststart"]
if wanted.youtube:
    wanted.youtube.mkdir(parents=True, exist_ok=True)
    subprocess.run([*ffmpeg, "-i", voice, "-b:a", "128k", "-movflags", "+faststart", wanted.youtube / "audio.m4a"], check=True)
    subprocess.run([*ffmpeg, *picture, wanted.youtube / "video.mp4"], check=True)
    media = "#VIDEO:v=abcdefghijk\n"
else:
    subprocess.run([*ffmpeg, "-i", voice, "-b:a", "160k", folder / "song.mp3"], check=True)
    media = "#MP3:song.mp3\n"
    if not wanted.no_video:
        subprocess.run([*ffmpeg, *picture, folder / "song.mp4"], check=True)
        media += "#VIDEO:song.mp4\n"
voice.unlink()
if wanted.cover:
    subprocess.run([*ffmpeg, "-f", "lavfi", "-i", "gradients=size=600x600:nb_colors=3:c0=0xff9a3c:c1=0xc2185b:c2=0x283593", "-frames:v", "1", folder / "cover.jpg"],
                   check=True)
    media += "#COVER:cover.jpg\n"

lines = [[(s + again * ROUND_BEATS, n, p) for s, n, p in line] for again in range(rounds) for line in LINES]
notes = "".join("".join(f": {s} {n} {p} la\n" for s, n, p in line) + f"- {line[-1][0] + line[-1][1] + 1}\n" for line in lines[:-1])
notes += "".join(f": {s} {n} {p} la\n" for s, n, p in lines[-1])
(folder / "song.txt").write_text(f"#ARTIST:Nobody\n#TITLE:{wanted.title}\n{media}#BPM:{BPM}\n#GAP:{GAP_MS}\n{notes}E\n")
