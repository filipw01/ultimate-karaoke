"""The real engine (creator/backend) with invented work: no models, no network, steps that take a moment.

Its queue, retries, files and answers are the engine's own, so the app is tried against what it will meet. Started like
the engine: `python main.py --port <n> --data-dir <folder>`, or by the app with `--engine-folder tools/fake-engine`.

A song's name says what happens to it: "Artist - Song that fails at align" fails there the first time, and
"engine dies" in the name ends the whole engine once, in the middle of the pitch. YouTube refuses a video
called "blocked 2 times" that often, and "private" always. Each download is a line of fake-asked.txt in the data folder: the time and the title.
UK_FAKE_STEP: seconds a step takes (default 0.3).
"""

import asyncio
import json
import os
import re
import shutil
import sys
import time
from pathlib import Path
from types import SimpleNamespace

BACKEND = Path(__file__).resolve().parents[4] / "creator" / "backend"
sys.path.insert(0, str(BACKEND))

import main as engine
import numpy as np
from fastapi.responses import StreamingResponse
from services import downloads, generation_steps, lyrics_search, usdb, vocal_separation
from services.youtube import YouTubeError, explain
from utils.app_paths import PORT, user_data_dir

STEP_SEC = float(os.environ.get("UK_FAKE_STEP", "0.3"))
LYRICS = "This is a song that no one wrote\nIt has a line for every note\nAnd when the music fades away\nWe sing it all another day"
happened = Path(user_data_dir(), "fake-happened.json")   # what went wrong already: once is enough, also after a restart


def once(session_id: str, what: str) -> bool:
    known = json.loads(happened.read_text()) if happened.exists() else []
    key = f"{session_id} {what}"
    if key in known:
        return False
    happened.write_text(json.dumps([*known, key]))
    return True


def work(session: dict, step: str, message: str, on_progress=None) -> None:
    """Takes the step's time, and fails if the song's title asks for it."""
    title = session.get("title") or ""
    for part in range(4):
        if on_progress:
            on_progress(part, 4)
        time.sleep(STEP_SEC / 4)
    if step == "pitch" and "engine dies" in title and once(session["id"], "dies"):
        os._exit(9)
    if f"fails at {step}" in title and once(session["id"], step):
        raise ValueError(message)


def session_of(path: str) -> dict:
    """The song a file belongs to."""
    keys = ("original_audio", "vocal_audio")
    return next(s for s in engine.sessions.values() if any(s.get(key) == path for key in keys))


# ── the steps ──
def separate(audio_path: str, output_dir: str):
    work(session_of(audio_path), "separate", "The separation ran out of memory.")
    made = [os.path.join(output_dir, f"made {name}.wav") for name in ("vocals", "instrumental")]
    for path in made:
        shutil.copyfile(audio_path, path)
    return tuple(made)


async def separate_with_roformer(session: dict, session_id: str, send):
    for percent in (0, 50):
        yield send("separating", "Separating…", percent=percent)
        await asyncio.sleep(STEP_SEC / 2)
    engine._store_extracted(session, session_id, *separate(session["original_audio"], os.path.join(engine.UPLOAD_DIR, session_id)))
    yield send("done", "Done")


async def find_lyrics(session_id: str, artist: str, title: str) -> dict:
    await asyncio.sleep(STEP_SEC)
    if "fails at lyrics" in title:
        return {"found": False}
    there = {"artist": artist, "track": f"{title} (Live)" if artist == "Invented 05" else title}
    return {"found": True, "text": LYRICS, "match": lyrics_search.match_of(artist, title, there)}


def lrclib(params: dict) -> list:
    """Two versions of every song: one of the length of the tones, one much longer."""
    title, artist = params.get("track_name") or "Found", params.get("artist_name") or "Somebody"
    return [{"id": 1, "trackName": title, "artistName": artist, "albumName": "Inventions", "duration": 2, "plainLyrics": LYRICS},
            {"id": 2, "trackName": f"{title} (Long)", "artistName": artist, "albumName": "", "duration": 200,
             "plainLyrics": f"{LYRICS}\nAnd one more line for the long one"}]


def usdb_login(client) -> None:
    """Nobody is asked: one password is right."""
    if client.password != "invented":
        raise usdb.UsdbLoginError("USDB didn't accept this username and password.")


async def transcribe(session_id: str, *_, **__):
    async def events():
        await asyncio.sleep(STEP_SEC)
        yield f"data: {json.dumps({'phase': 'done', 'message': '', 'text': LYRICS})}"
    return SimpleNamespace(body_iterator=events())


async def subtitles(session_id: str, *_):
    await asyncio.sleep(STEP_SEC)
    return {"text": LYRICS}


def tempo(vocal_path: str, original_path) -> dict:
    work(session_of(vocal_path), "tempo", "No beat was found.")
    return {"bpm": 120.0, "audio_duration": 20.0, "beat_phase_sec": 0.0}


def pitch(vocal_path: str, engine_name=None) -> dict:
    work(session_of(vocal_path), "pitch", "The pitch model gave no answer.")
    times = np.arange(0, 20, 0.01)
    return {"times": times, "frequencies": np.full(len(times), 220.0), "midi_notes": np.where(times < 11, 57.0, 0.0),   # the last note ends there
            "confidences": np.ones(len(times)), "method": engine_name or "FCPE"}


def align(vocal_path: str, lyrics: str, language: str, pitch_data: dict, bpm: float, *, on_progress=None, engine=None, **_) -> dict:
    from services.alignment_whisper import parse_lyrics
    work(session_of(vocal_path), "align", "The lyrics don't fit the audio: 43 syllables, voice for 12.", on_progress)
    syllables = [(syllable, number) for number, line in enumerate(parse_lyrics(lyrics)) for syllable in line]
    texts = [s.get("syllable") or s.get("text") if isinstance(s, dict) else str(s) for s, _ in syllables]
    timings = [{"syllable": text, "start": 1 + i * 0.3, "end": 1.2 + i * 0.3, "confidence": 1.0, "is_rap": False,
                "method": "ctc", "line_index": number} for i, (text, (_, number)) in enumerate(zip(texts, syllables))]
    if session_of(vocal_path).get("artist") == "Invented 06":   # the second line is a guess, the third has one
        third = next(t for t in timings if t["line_index"] == 2)
        for timing in [t for t in timings if t["line_index"] == 1] + [third]:
            timing["confidence"] = 0.2
    return {"timings": timings, "engine": engine or "ctc", "gap_ms": 1000, "bpm": 480.0}


def notes(vocal_path: str, timings: list, *_, on_progress=None, **__) -> dict:
    work(session_of(vocal_path), "notes", "The note model gave no answer.", on_progress)
    return {"timings": [{**t, "midi_note": 57 + i % 7} for i, t in enumerate(timings)], "game_found": len(timings)}


real_write = generation_steps.write


def write(*args, **values) -> dict:
    work(engine.sessions[values["name"]], "write", "The disk is full.")
    return real_write(*args, **values)


# ── YouTube ──
class YouTube:
    """Three videos for every search. A download is one of the songs that were uploaded."""
    VIDEO = "fakeVideo0{}"

    def inspect(self, vid: str) -> dict:
        downloads.require(lambda: downloads.youtube_tools(engine.TOOLS_DIR))
        if vid.startswith("missing"):
            raise YouTubeError("This video isn't available.")
        return {"id": vid, "title": f"The Inventors - Video {vid[-2:]}", "channel": "The Inventors", "uploader": "The Inventors",
                "duration": 20, "language": "en"}

    def search(self, query: str) -> list:
        downloads.require(lambda: downloads.youtube_tools(engine.TOOLS_DIR))
        if "music video" in query:   # the autosave looks for a video to go with the song
            return []
        return [{"url": f"https://www.youtube.com/watch?v={self.VIDEO.format(i)}", "title": f"{query} {i}", "channel": "The Inventors",
                 "duration": 180 + i, "song": {"artist": "The Inventors", "title": f"{query} {i}"}, "thumbnail": ""} for i in (1, 2, 3)]

    def download_audio(self, vid: str, folder: str, *_, **__) -> str:
        # Every search finds the same videos: the queue's song that is at its download comes first
        waiting = [s for s in engine.sessions.values() if s.get("youtube_download_id") == vid and not s.get("original_audio")]
        session = min(waiting, key=lambda s: (s.get("processing_queue") or {}).get("state") != "downloading")
        title = session.get("title") or ""
        with open(Path(user_data_dir(), "fake-asked.txt"), "a") as asked:
            asked.write(f"{time.time():.2f} {title}\n")
        work(session, "download", "")
        if blocked := re.search(r"blocked (\d) times", title):
            if any(once(session["id"], f"blocked {number}") for number in range(int(blocked[1]))):
                raise explain("ERROR: [youtube] fakeVideo01: Sign in to confirm you\u2019re not a bot.")
        if "private" in title:
            raise explain("ERROR: [youtube] fakeVideo01: Private video. Sign in if you've been granted access")
        if vid == "failVideo01":
            raise YouTubeError("This video isn't available in your country.")
        path = os.path.join(folder, "download.wav")
        source = os.environ.get("UK_FAKE_AUDIO") or next(s["original_audio"] for s in engine.sessions.values() if s.get("original_audio"))
        shutil.copyfile(source, path)
        return path

    def __getattr__(self, name):
        def unavailable(*_, **__):
            raise YouTubeError("There is no network here.")
        return unavailable


# ── setup: two models are missing until they were "downloaded" ──
downloaded = Path(user_data_dir(), "fake-models")


def model_status() -> dict:
    there = downloaded.exists() or "UK_FAKE_SETUP" not in os.environ
    return {"ffmpeg": True, "whisperx": True, "demucs": True, "wav2vec2": True, "aligner": there, "pitch": True, "notes": there,
            "missing_packages": [], "ready": there}


async def setup_download():
    async def events():
        for step, name in (("aligner", "Lyrics aligner"), ("notes", "Note model")):
            for percent in range(0, 100, 20):
                yield f"data: {json.dumps({'type': 'progress', 'step': step, 'message': f'{name}…', 'percent': percent})}\n\n"
                await asyncio.sleep(STEP_SEC / 2)
            yield f"data: {json.dumps({'type': 'done', 'step': step, 'message': f'{name} ready'})}\n\n"
        downloaded.touch()
        yield f"data: {json.dumps({'type': 'complete'})}\n\n"
    return StreamingResponse(events(), media_type="text/event-stream")


# ── the other downloads: with UK_FAKE_SETUP none is there until it was "downloaded"; none comes from the network ──
fetched = Path(user_data_dir(), "fake-downloads")
real_entry = downloads._entry


def entry(id: str, *args, **values) -> dict:
    made = real_entry(id, *args, **values)
    there = "UK_FAKE_SETUP" not in os.environ or (fetched / id).exists() or (made["in_setup"] and downloaded.exists())
    return {**made, "installed": there}


def how(id: str, *_):
    total = downloads.find(id, "", engine.TOOLS_DIR)["bytes"]

    def fetch(on_progress):
        for part in range(8):
            on_progress(total * part // 8, total)
            time.sleep(STEP_SEC / 2)
        fetched.mkdir(exist_ok=True)
        (fetched / id).touch()
    return fetch


lyrics_search.fetch = lrclib
usdb.UsdbClient.login = usdb_login
downloads._entry, downloads._how, downloads.POLL_SEC = entry, how, 0.1
vocal_separation.DEMUCS_AVAILABLE = True
vocal_separation.separate_vocals = separate
for step in (tempo, pitch, align, notes, write):
    setattr(generation_steps, step.__name__, step)
engine.processing_queue.find_lyrics = find_lyrics
engine._roformer_extraction = separate_with_roformer
engine.transcribe_stream = transcribe
engine.youtube_subtitles = subtitles
engine._youtube = YouTube
engine.song_autosave.youtube = YouTube
engine._check_model_status = model_status
for route in engine.app.router.routes:
    if getattr(route, "path", "") == "/api/setup/download":
        engine.app.router.routes.remove(route)
        break
engine.app.add_api_route("/api/setup/download", setup_download)

if __name__ == "__main__":
    import uvicorn
    uvicorn.run(engine.app, host="127.0.0.1", port=PORT, log_level="info")
