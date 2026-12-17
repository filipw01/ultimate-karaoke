#!/usr/bin/env python3
"""The song for tools/song-check.sh: 20 seconds in which a generated voice sings the notes, a little flat, with a video whose
picture moves. Usage: tools/song-check-song.py <folder for it>. Needs ffmpeg."""
import math
import struct
import subprocess
import sys
import wave
from pathlib import Path

BPM, GAP_MS, RATE, SECONDS = 150, 2000, 48000, 20
#        start, length, pitch
LINES = [[(0, 6, 0), (8, 6, 2), (16, 6, 4), (24, 6, 5)], [(36, 6, 7), (44, 6, 5), (52, 6, 4), (60, 6, 2)],
         [(72, 8, 0), (84, 8, 4), (96, 8, 7), (108, 8, 12)], [(124, 6, 7), (132, 6, 4), (140, 10, 0)]]

folder = Path(sys.argv[1])
folder.mkdir(parents=True)
samples = [0.0] * (RATE * SECONDS)
for start, length, pitch in (note for line in LINES for note in line):
    # A beat of the file is a quarter of one of BPM
    at = lambda beat: GAP_MS / 1000 + beat * 60 / BPM / 4
    first, last = int(at(start) * RATE), int(at(start + length) * RATE)
    hz = 440 * 2 ** ((60 + pitch - 0.3 - 69) / 12)
    for i in range(first, min(last, len(samples))):
        t, fade = (i - first) / RATE, min((i - first) / 480, (last - i) / 480, 1)
        samples[i] = 0.3 * fade * sum(a * math.sin(math.tau * hz * h * t) for a, h in ((0.5, 1), (0.3, 2), (0.2, 3)))
with wave.open(str(folder / "voice.wav"), "wb") as file:
    file.setparams((1, 2, RATE, 0, "NONE", ""))
    file.writeframes(b"".join(struct.pack("<h", int(32000 * s)) for s in samples))
ffmpeg = ["ffmpeg", "-v", "error", "-y"]
subprocess.run([*ffmpeg, "-i", folder / "voice.wav", "-b:a", "160k", folder / "song.mp3"], check=True)
subprocess.run([*ffmpeg, "-f", "lavfi", "-i", f"testsrc2=size=1280x720:rate=30:duration={SECONDS}", "-pix_fmt", "yuv420p", "-preset", "veryfast",
                folder / "song.mp4"], check=True)
(folder / "voice.wav").unlink()
notes = "".join("".join(f": {s} {n} {p} la\n" for s, n, p in line) + f"- {line[-1][0] + line[-1][1] + 1}\n" for line in LINES[:-1])
notes += "".join(f": {s} {n} {p} la\n" for s, n, p in LINES[-1])
(folder / "song.txt").write_text(f"#ARTIST:Nobody\n#TITLE:Twenty seconds\n#MP3:song.mp3\n#VIDEO:song.mp4\n#BPM:{BPM}\n#GAP:{GAP_MS}\n{notes}E\n")
