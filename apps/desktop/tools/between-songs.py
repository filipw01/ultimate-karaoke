#!/usr/bin/env python3
"""The house of tools/between-check.sh: songs of noise, all equally loud, beside the made one with a voice, a past evening and
the guests' ratings. The settings are those of somebody who had the music off and never saw the rating columns.
Usage: tools/between-songs.py <work folder>"""
import json
import random
import shutil
import sqlite3
import struct
import subprocess
import sys
import wave
from datetime import datetime, timedelta, timezone
from pathlib import Path

work = Path(sys.argv[1]).resolve()
songs, settings, here = work / "songs", work / "data" / "settings", Path(__file__).resolve().parent
settings.mkdir(parents=True, exist_ok=True)
subprocess.run([sys.executable, here / "song-check-song.py", songs / "Nobody - Twenty seconds"], check=True)
RATE = 48000
random.seed(1)
# No pitch in it: no microphone takes it for a singer
noise = b"".join(struct.pack("<h", int(random.gauss(0, 2500))) for _ in range(RATE * 5))
with wave.open(str(work / "noise.wav"), "wb") as file:
    file.setparams((1, 2, RATE, 0, "NONE", ""))
    file.writeframes(noise * 12)
# As the songs people have: in a 16-bit file mpv rounds the volume to steps of 1/256, up to 3 dB off where it is low
subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", work / "noise.wav", "-b:a", "192k", work / "noise.mp3"], check=True)
names = [("Hiss", "Noise 1"), ("Hum", "Noise 2"), ("Rain", "Noise 3"), ("Noise makers", "Quiet"), ("Wind", "Storm")]
for artist, title in names:
    folder = songs / f"{artist} - {title}"
    folder.mkdir()
    shutil.copy(work / "noise.mp3", folder / "song.mp3")
    (folder / "song.txt").write_text(f"#ARTIST:{artist}\n#TITLE:{title}\n#MP3:song.mp3\n#BPM:240\n#GAP:100\n: 0 4 5 One \n: 800 4 7 two\nE\n")
source = "betweencheck"
(settings / "sources.json").write_text(json.dumps({"sources": [
    {"id": source, "type": "LocalFolder", "label": "songs", "path": str(songs), "enabled": True}], "usdbHidden": False}))
(settings / "app.json").write_text(json.dumps({
    "lightTheme": True, "nowPlayingHidden": True, "noteBarStyle": "Black", "showRatingsColumn": False, "showLikedColumn": False,
    "showAccuracyColumn": False, "disableBackgroundMusic": True, "showBrokenSongs": True, "language": "en"}))
# The one with a voice is not as loud as the noise. What is marked as broken is not played between songs.
voice = next((songs / "Nobody - Twenty seconds").glob("*.txt"))
(settings / "marks.json").write_text(json.dumps({"marks": [
    {"songId": f"{source}::{voice}", "artist": "Nobody", "title": "Twenty seconds", "broken": True}]}))

schema = (here / "../../../crates/uk-store/src/database.rs").resolve().read_text()
tables = schema[schema.index("CREATE TABLE IF NOT EXISTS song_ratings"):]
db = sqlite3.connect(work / "data" / "library.db")
db.executescript(tables[:tables.index('";')])
song_id = lambda n: f"{source}::{songs / f'{names[n][0]} - {names[n][1]}' / 'song.txt'}"
utc = lambda moment: moment.strftime("%Y-%m-%dT%H:%M:%SZ")
yesterday = datetime.now(timezone.utc) - timedelta(days=1)
for n, stars in {0: [(5, 4), (4, 4), (4, 5)], 1: [(5, 3)], 2: [(2, 5), (3, 5)]}.items():
    for phone, (liked, accuracy) in enumerate(stars):
        db.execute("INSERT INTO song_ratings VALUES (?,?,?,?,?,?,?)", (song_id(n), f"phone{phone}", liked, accuracy, utc(yesterday), *names[n]))
evening = db.execute("INSERT INTO singing_sessions (name, started_utc, ended_utc) VALUES (NULL,?,?)",
                     (utc(yesterday), utc(yesterday + timedelta(hours=1)))).lastrowid
for turn, n in enumerate([0, 1, 0, 2, 3]):
    sung = db.execute("INSERT INTO performances (session_id, song_id, artist, title, started_utc, sung_sec, length_sec, finished, speed) "
                      "VALUES (?,?,?,?,?,200,210,1,1)", (evening, song_id(n), *names[n], utc(yesterday + timedelta(minutes=5 * turn)))).lastrowid
    for player, name in enumerate(["Ala", "Olek"], 1):
        score = 5200 + 700 * turn - 900 * (player == 2 and turn % 2)
        db.execute("INSERT INTO performance_singers (performance_id, player_id, name, voice, score, max_score, possible_score, sang) "
                   "VALUES (?,?,?,0,?,10000,10000,1)", (sung, player, name, score))
db.commit()
