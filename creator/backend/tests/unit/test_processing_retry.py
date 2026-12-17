"""Retry, pause and regeneration in the queue, with the real generation and only the models stubbed."""

import asyncio
import json
from pathlib import Path

import numpy as np
import pytest
from fastapi import HTTPException
from starlette.requests import Request

from services.pipeline_steps import InvalidRetry
from services.processing_queue import ProcessingQueue
from services.song_tags import carry_tags, without_draft


def request(body=None, origin=b"tauri://localhost"):
    async def receive():
        return {"type": "http.request", "body": json.dumps(body or {}).encode(), "more_body": False}
    return Request({"type": "http", "method": "POST", "path": "/", "query_string": b"",
                    "headers": [(b"origin", origin), (b"content-type", b"application/json")]}, receive)


class Studio:
    """The app with a data folder of its own. `calls` lists the expensive work in the order it ran."""

    def __init__(self, main, folder, monkeypatch):
        from services import generation_steps
        self.main, self.folder, self.calls, self.published = main, folder, [], []
        self.fail = {}        # step → error
        self.engine_used = None   # of the alignment, when it isn't the one asked for
        self.during = {}      # step → what happens while it runs
        self.lrclib = "Hello hello"
        self.charts = 0
        self.sessions = {}
        for key in ("UPLOAD_DIR", "SESSIONS_DIR", "DOWNLOADS_DIR"):
            (folder / key).mkdir()
            monkeypatch.setattr(main, key, str(folder / key))
        monkeypatch.setattr(main, "sessions", self.sessions)

        def work(step, output):
            def run(*args, **kwargs):
                self.calls.append(step if step != "align" else f"align {kwargs['engine']}")
                self.during.get(step, lambda: None)()
                if step in self.fail:
                    raise RuntimeError(self.fail[step])
                return output(*args, **kwargs)
            return run
        timings = [{"syllable": "Hel", "start": 1.0, "end": 1.4, "midi_note": 60, "line_index": 0}]
        for step, output in {
            "tempo": lambda *a: {"bpm": 120.0, "beat_phase_sec": 0.0, "audio_duration": 30.0},
            "pitch": lambda *a: {"times": np.arange(3.0), "frequencies": np.full(3, 220.0), "method": "FCPE",
                                 "midi_notes": np.full(3, 57.0), "confidences": np.ones(3)},
            "align": lambda *a, **k: {"timings": timings, "bpm": 600.0, "gap_ms": 1000,
                                      "engine": self.engine_used or k["engine"],
                                      "words": len(a[1].split())},
            "notes": lambda vocal, aligned, *a, **k: {"timings": aligned, "game_found": True},
            "write": self.write,
        }.items():
            monkeypatch.setattr(generation_steps, step, work(step, output))
        self.start()
        monkeypatch.setattr(main, "processing_queue", self.queue)
        self.monkeypatch = monkeypatch

    def write(self, timings, pitch, *, downloads_dir, name, artist, title, previous_chart, **rest):
        self.charts += 1
        number = self.charts
        files = {f"{kind}_file": f"{name}_{number}.{kind}" for kind in ("txt", "midi", "summary")}
        chart = f"#TITLE:{title}\n#ARTIST:{artist}\n#BPM:600\n: {number} 4 12 Hel\nE\n"
        chart = carry_tags(chart, previous_chart, draft=True)
        for file in files.values():
            Path(downloads_dir, file).write_text(chart)
        return {**files, "ultrastar_content": chart, "pitch_method": "FCPE", "alignment_method": "stub"}

    def start(self):
        """A queue as at the start of the app."""
        main = self.main

        async def separate(sid, engine="demucs"):
            self.calls.append(f"separate {engine}")
            self.during.get("separate", lambda: None)()
            stems = self.folder / f"{sid}_vocals.wav"
            stems.write_bytes(b"v" * len(self.calls))
            self.sessions[sid]["vocal_audio"] = str(stems)

        async def find(sid, artist, title):
            self.calls.append("lrclib")
            return {"found": bool(self.lrclib), "text": self.lrclib, "match": {"asked": title, "found": "Other"}}

        async def lyrics_from(session, source, settings):
            self.calls.append(source)
            return "heard words"

        async def download(session):
            self.calls.append("download")
            session["original_audio"] = str(self.folder / "mix.wav")

        self.queue = ProcessingQueue(self.sessions, main.save_session, separate, find, main.submit_lyrics,
                                     main._generate_queued, download, self.published.append,
                                     separate_with=separate, lyrics_from=lyrics_from, before_step=main._require_downloads)
        return self.queue

    def restart(self):
        self.sessions.clear()
        self.main.load_sessions()
        self.monkeypatch.setattr(self.main, "processing_queue", self.start())

    def add(self, sid="song", **fields):
        mix = self.folder / f"{sid}.wav"
        mix.write_bytes(b"mix")
        self.sessions[sid] = {"id": sid, "original_audio": str(mix), "vocal_audio": None, "lyrics": None,
                              "artist": "Singer", "title": "Song", "status": "uploaded", "created_at": 1, **fields}
        self.queue.enqueue(self.sessions[sid], mix.name, "en")
        return self.sessions[sid]

    async def finish(self):
        """What ran until the queue stopped."""
        self.queue.start()
        if self.queue.worker:
            await self.queue.worker
        ran, self.calls[:] = list(self.calls), []
        return ran

    def row(self, sid="song"):
        row = next(row for row in self.queue.items() if row["id"] == sid)
        return {**row, "steps": {step["step"]: step for step in row["steps"]}}


@pytest.fixture
def studio(tmp_path, monkeypatch):
    import main
    return Studio(main, tmp_path, monkeypatch)


FIRST_RUN = ["separate demucs", "lrclib", "tempo", "pitch", "align ctc", "notes", "write"]


def test_a_song_without_lyrics_goes_on_with_pasted_ones_without_separating_again(studio):
    async def run():
        studio.lrclib = ""
        studio.add()
        assert await studio.finish() == ["separate demucs", "lrclib"]
        row = studio.row()
        assert row["state"] == "failed" and row["steps"]["lyrics"]["state"] == "failed"
        assert row["steps"]["separate"]["state"] == "done"

        studio.restart()   # what is done is still done
        plan = await studio.main.retry_queued_song("song", request(
            {"settings": {"lyrics": {"source": "text", "text": "Hello again"}}}))
        assert plan["rerun"] == ["lyrics", "tempo", "pitch", "align", "notes", "write"]
        assert plan["reused"] == ["download", "separate"]
        assert await studio.finish() == ["tempo", "pitch", "align ctc", "notes", "write"]
        row = studio.row()
        assert row["state"] == "ready" and {step["state"] for step in row["steps"].values()} == {"done"}
        assert studio.sessions["song"]["lyrics"].lower() == "hel-lo a-gain"
        assert "text" not in row["steps"]["lyrics"]["settings"]
    asyncio.run(run())


def test_a_finished_song_is_aligned_again_with_another_engine(studio):
    async def run():
        studio.add()
        assert await studio.finish() == FIRST_RUN
        first = studio.sessions["song"]["result"]["ultrastar_content"]
        studio.restart()

        ask = {"from_step": "align", "settings": {"align": {"engine": "legacy"}}}
        before = json.dumps(studio.sessions, default=str)
        plan = await studio.main.retry_queued_song("song", request({**ask, "dry_run": True}))
        assert plan["rerun"] == ["align", "notes", "write"]
        assert json.dumps(studio.sessions, default=str) == before and studio.queue.worker is None

        await studio.main.retry_queued_song("song", request(ask))
        assert await studio.finish() == ["align legacy", "notes", "write"]
        row = studio.row()
        assert row["state"] == "ready" and row["draft"]
        assert row["steps"]["align"]["settings"] == {"engine": "legacy"}
        assert row["steps"]["pitch"]["reused"] and row["steps"]["tempo"]["reused"]
        backups = studio.main._list_backups(studio.main.SESSIONS_DIR, "song")
        assert len(backups) == 1
        assert studio.main._restore_backup(studio.main.SESSIONS_DIR, "song", backups[0]["ts"]) == first
        # The song keeps its setting: from the notes on, the alignment it has now stays.
        await studio.main.retry_queued_song("song", request({"from_step": "notes"}))
        assert await studio.finish() == ["notes", "write"]
        # None goes back to the default.
        await studio.main.retry_queued_song("song", request({"from_step": "align", "settings": {"align": {"engine": None}}}))
        assert await studio.finish() == ["align ctc", "notes", "write"]
    asyncio.run(run())


def test_an_alignment_asked_for_is_not_replaced_by_a_worse_one(studio):
    async def run():
        studio.engine_used = "energy"
        studio.add()
        assert await studio.finish() == FIRST_RUN               # by default the fallbacks count: a chart is better than none
        assert studio.row()["state"] == "ready"
        chart = studio.sessions["song"]["result"]["txt_file"]
        studio.queue.retry(studio.sessions["song"], "align", {"align": {"engine": "legacy"}})
        assert await studio.finish() == ["align legacy"]
        row = studio.row()
        assert row["state"] == "failed" and "left as it is" in row["error"]
        assert studio.sessions["song"]["status"] == "generated"
        assert studio.sessions["song"]["result"]["txt_file"] == chart
        studio.engine_used = None
        studio.queue.retry(studio.sessions["song"])
        assert await studio.finish() == ["align legacy", "notes", "write"]
    asyncio.run(run())


def test_a_retry_that_fails_keeps_the_old_chart_and_says_so(studio):
    async def run():
        studio.add()
        await studio.finish()
        chart = studio.sessions["song"]["result"]["txt_file"]
        studio.fail["notes"] = "no notes"
        studio.queue.retry(studio.sessions["song"], "align")
        assert await studio.finish() == ["align ctc", "notes"]
        row = studio.row()
        assert (row["state"], row["error"]) == ("failed", "no notes")
        assert studio.sessions["song"]["result"]["txt_file"] == chart and Path(studio.main.DOWNLOADS_DIR, chart).exists()
        assert "replaces" not in row and "lyrics_before" not in row
        studio.fail.clear()
        studio.restart()
        assert studio.row()["state"] == "failed"
        # "Retry as it was": without a step, from the one that failed. The alignment is there.
        assert studio.queue.plan_retry(studio.sessions["song"])["rerun"] == ["notes", "write"]
        studio.queue.retry(studio.sessions["song"])
        assert await studio.finish() == ["notes", "write"]
        assert studio.row()["state"] == "ready"
    asyncio.run(run())


@pytest.mark.parametrize("step, ran, left", [
    ("separate", ["separate demucs"], ["lrclib", "tempo", "pitch", "align ctc", "notes", "write"]),
    ("pitch", FIRST_RUN[:4], ["align ctc", "notes", "write"]),
])
def test_a_pause_stops_after_the_running_step_and_nothing_is_done_twice(studio, step, ran, left):
    async def run():
        studio.during[step] = studio.queue.pause
        studio.add()
        assert await studio.finish() == ran
        assert studio.row()["state"] == "waiting"
        assert (await studio.main.get_processing_queue())["paused"]
        assert await studio.finish() == []                       # a new song doesn't start it either
        studio.during.clear()
        assert await studio.main.resume_paused_queue(request()) == {"paused": False}
        assert await studio.finish() == left
        assert studio.row()["state"] == "ready"
    asyncio.run(run())


def test_a_restart_in_the_middle_of_a_retry_goes_on_with_what_is_left(studio):
    async def run():
        studio.add()
        await studio.finish()
        studio.during["pitch"] = studio.queue.pause              # as if the app was closed after this step
        studio.queue.retry(studio.sessions["song"], "pitch", {"pitch": {"engine": "pyin"}})
        assert await studio.finish() == ["pitch"]
        studio.restart()
        assert await studio.finish() == ["notes", "write"]
        assert studio.row()["steps"]["pitch"]["settings"] == {"engine": "pyin"}
    asyncio.run(run())


def test_a_chart_marked_done_needs_a_yes(studio):
    async def run():
        session = studio.add()
        await studio.finish()
        session["result"]["ultrastar_content"] = without_draft(session["result"]["ultrastar_content"])
        with pytest.raises(HTTPException) as error:
            await studio.main.retry_queued_song("song", request({"from_step": "align"}))
        assert error.value.status_code == 409 and "done" in error.value.detail
        assert studio.row()["state"] == "ready"
        await studio.main.retry_queued_song("song", request({"from_step": "align", "replace_done": True}))
        assert await studio.finish() == ["align ctc", "notes", "write"]
    asyncio.run(run())


def test_lyrics_the_user_corrected_survive_a_new_separation_but_not_a_new_search(studio):
    async def run():
        session = studio.add()
        await studio.finish()
        await studio.main.submit_lyrics("song", "My own words", "Singer", "Song", "en")
        own = session["lyrics"]
        studio.queue.retry(session, "separate", {"separate": {"engine": "roformer"}})
        assert await studio.finish() == ["separate roformer", "tempo", "pitch", "align ctc", "notes", "write"]
        assert session["lyrics"] == own
        studio.queue.retry(session, "lyrics", {"lyrics": {"source": "whisper"}})
        assert (await studio.finish())[:1] == ["whisper"]
        assert session["lyrics"].lower() == "heard words"
    asyncio.run(run())


def test_a_song_without_a_name_gets_one_with_the_retry(studio):
    async def run():
        studio.add(artist=None, title=None)
        assert await studio.finish() == ["separate demucs"]
        assert "Artist and title" in studio.row()["error"]
        await studio.main.retry_queued_song("song", request({"artist": "Singer ", "title": "Song"}))
        assert await studio.finish() == FIRST_RUN[1:]
        assert (studio.sessions["song"]["artist"], studio.sessions["song"]["song_confirmed"]) == ("Singer", True)
    asyncio.run(run())


def test_several_songs_are_retried_and_a_refused_one_does_not_stop_the_others(studio):
    async def run():
        for sid in ("a", "b"):
            studio.add(sid)
        await studio.finish()
        studio.queue.pause()
        answer = await studio.main.retry_queued_songs(request(
            {"ids": ["a", "gone", "b", "a"], "from_step": "notes", "settings": {"notes": {"melisma": False}}}))
        assert [song["id"] for song in answer["queued"]] == ["a", "b"]
        assert [(song["id"], song["status"]) for song in answer["refused"]] == [("gone", 404)]
        answer = await studio.main.retry_queued_songs(request({"ids": ["a"], "from_step": "notes"}))
        assert answer["refused"][0]["status"] == 409
        studio.queue.resume()
        assert await studio.finish() == ["notes", "write"] * 2
    asyncio.run(run())


def test_requests_that_make_no_sense(studio):
    async def run():
        studio.add()
        await studio.finish()
        for body, words in (({"from_step": "mix"}, "Unknown step"), ({}, "Choose the step"),
                            ({"from_step": "align", "settings": {"align": {"engine": "best"}}}, "align.engine"),
                            ({"from_step": "lyrics", "settings": {"lyrics": {"source": "text", "text": " "}}}, "Enter the lyrics"),
                            ({"from_step": "download"}, "YouTube link"),
                            ({"from_step": "download", "settings": {"download": {"url": "https://example.com"}}}, "YouTube video link")):
            with pytest.raises(HTTPException) as error:
                await studio.main.retry_queued_song("song", request(body))
            assert error.value.status_code == 400 and words in error.value.detail
        for call in (studio.main.retry_queued_song, studio.main.remove_queued_song):
            with pytest.raises(HTTPException) as error:
                await call("song", request({}, origin=b"https://other.invalid"))
            assert error.value.status_code == 403
        assert studio.row()["state"] == "ready"
    asyncio.run(run())


def test_another_video_is_downloaded_and_everything_after_it_runs_again(studio):
    async def run():
        session = studio.add()
        await studio.finish()
        studio.queue.retry(session, "download", {"download": {"url": "https://youtu.be/abcdefghijk"}})
        assert await studio.finish() == ["download", *FIRST_RUN]
        assert session["youtube_url"] == "https://www.youtube.com/watch?v=abcdefghijk"
    asyncio.run(run())


def test_a_song_is_taken_out_of_the_queue_and_its_files_go_with_the_project(studio):
    async def run():
        studio.lrclib = ""
        studio.add("failed")
        await studio.finish()
        studio.queue.pause()
        studio.add("waiting")
        for sid in ("failed", "waiting"):
            assert await studio.main.remove_queued_song(sid, request()) == {"status": "ok"}
            assert sid in studio.sessions
        assert studio.queue.items() == []
        with pytest.raises(HTTPException) as error:
            await studio.main.remove_queued_song("waiting", request())
        assert error.value.status_code == 404

        studio.lrclib = "Hello"
        studio.queue.resume()
        busy = []
        def remove():
            with pytest.raises(Exception, match="being processed"):
                studio.queue.remove(studio.sessions["song"])
            busy.append(True)
        studio.during["align"] = remove
        studio.add()
        await studio.finish()
        assert busy
        steps = Path(studio.main._steps_dir("song"))
        assert sorted(p.name for p in steps.iterdir()) == ["align.json", "notes.json", "pitch.npz"]
        await studio.main.delete_session_endpoint("song")
        assert not steps.parent.exists()
    asyncio.run(run())


def test_a_library_chart_is_generated_again(studio, tmp_path, monkeypatch):
    main = studio.main
    from services import song_library
    folder = tmp_path / "Singer - Song"
    folder.mkdir()
    chart = folder / "song.txt"
    monkeypatch.setattr(song_library, "library_chart_path", lambda *parts: chart)
    opened = []

    async def open_chart(*parts):
        opened.append(parts)
        studio.sessions["lib"] = {"id": "lib", "original_audio": str(tmp_path / "m.wav"), "vocal_audio": str(tmp_path / "v.wav"),
                                  "lyrics": "", "artist": "Singer", "title": "Song", "language": "en", "imported": True,
                                  "result": {"txt_file": "old.txt", "ultrastar_content": chart.read_text()}}
        return "lib", {}
    monkeypatch.setattr(main, "_open_library_chart", open_chart)
    body = {"folder": str(tmp_path), "chart": "Singer - Song/song.txt"}

    async def run():
        chart.write_text("#TITLE:Song\n#ARTIST:Singer\n#BPM:300\n: 0 4 12 Old\nE\n")
        with pytest.raises(HTTPException) as error:
            await main.queue_library_chart(request(body))
        assert error.value.status_code == 409 and not opened
        answer = await main.queue_library_chart(request({**body, "replace_done": True}))
        assert answer["session_id"] == "lib" and "separate" in answer["reused"]
        assert await studio.finish() == FIRST_RUN[1:]
        assert studio.row("lib")["state"] == "ready" and studio.row("lib")["filename"] == "song.txt"
        assert len(main._list_backups(main.SESSIONS_DIR, "lib")) == 1
    asyncio.run(run())


def test_separating_with_roformer_reports_progress_and_fails_like_a_step(studio):
    main, seen = studio.main, []
    session = studio.sessions["song"] = {"id": "song"}
    outcome = ["done"]

    async def extraction(_session, _sid, send):
        yield send("downloading", "Downloading…", percent=40)
        seen.append(dict(session["generation_progress"]))
        yield send("heartbeat", "", elapsed=3, percent=70)
        seen.append(dict(session["generation_progress"]))
        yield send(outcome[0], "No space left")
    studio.monkeypatch.setattr(main, "_roformer_extraction", extraction)

    asyncio.run(main._separate_queued("song", "roformer"))
    assert seen == [{"step": "separate", "percent": 40}, {"step": "separate", "percent": 70}]
    assert "generation_progress" not in session
    outcome[0] = "error"
    with pytest.raises(main.ServiceError) as error:
        asyncio.run(main._separate_queued("song", "roformer"))
    assert error.value.detail == "No space left" and "generation_progress" not in session


def test_lyrics_from_whisper_and_from_subtitles_come_from_step_2(studio):
    from starlette.responses import StreamingResponse
    main, asked = studio.main, []
    events = [{"phase": "loading", "message": ""}, {"phase": "done", "text": "heard\nwords"}]

    async def transcribe(sid, language, use_cleaned, model, passage_seconds):
        asked.append((sid, language, use_cleaned, model, passage_seconds))
        async def stream():
            for event in events:
                yield f"data: {json.dumps(event)}\n\n"
        return StreamingResponse(stream())

    async def subtitles(sid):
        return {"text": "from the video"}
    studio.monkeypatch.setattr(main, "transcribe_stream", transcribe)
    studio.monkeypatch.setattr(main, "youtube_subtitles", subtitles)
    session = {"id": "song", "language": "pl"}
    assert asyncio.run(main._lyrics_for_queue(session, "whisper", {"model": "fast"})) == "heard\nwords"
    asyncio.run(main._lyrics_for_queue(session, "whisper", {"passage_seconds": 8}))
    assert asked == [("song", "pl", False, "fast", None), ("song", "pl", False, "balanced", 8)]
    assert asyncio.run(main._lyrics_for_queue(session, "youtube", {})) == "from the video"
    events[1] = {"phase": "error", "message": "out of memory"}
    with pytest.raises(main.ServiceError) as error:
        asyncio.run(main._lyrics_for_queue(session, "whisper", {}))
    assert error.value.detail == "out of memory"


def upload(name="found.wav"):
    import io
    from fastapi import UploadFile
    return UploadFile(file=io.BytesIO(b"the user's file"), filename=name)


@pytest.fixture
def uploads(studio, monkeypatch):
    """Uploads into the studio's songs, without ffmpeg."""
    main = studio.main
    from services import song_details
    monkeypatch.setattr(main, "_require_audio", lambda path: None)
    monkeypatch.setattr(main, "_normalize_audio_to_wav", lambda path, name: (path, name))
    monkeypatch.setattr(song_details, "song_details", lambda path, name, ffprobe: {
        "filename": None, "tags_name": None, "artist": "", "title": Path(name).stem})
    return studio


@pytest.mark.parametrize("failed_again", [False, True])
def test_a_file_uploaded_after_a_failed_download_is_used_instead_of_the_link(uploads, failed_again):
    studio = uploads
    Path(studio.main.UPLOAD_DIR, "song").mkdir()

    async def dead(_session):
        studio.calls.append("download")
        raise RuntimeError("This video is gone")

    async def run():
        studio.queue.download = dead
        session = studio.add(original_audio=None, youtube_download_id="abcdefghijk")
        assert await studio.finish() == ["download"]
        if failed_again:   # a retry of the link, which is what keeps asking for it
            studio.queue.retry(session)
            assert await studio.finish() == ["download"]
        assert studio.row()["steps"]["download"]["state"] == "failed"
        await studio.main.upload_mix_audio("song", upload(), keep_names=True)
        studio.restart()
        studio.queue.download = dead
        row = studio.row()
        assert row["steps"]["download"]["state"] == "done" and not row["steps"]["download"]["error"]
        assert "download" in studio.queue.plan_retry(studio.sessions["song"])["reused"]
        studio.queue.retry(studio.sessions["song"])
        assert await studio.finish() == FIRST_RUN
        assert studio.row()["state"] == "ready" and studio.sessions["song"]["original_audio"].endswith("found.wav")
        # Asked for by name, the link is tried again.
        studio.queue.retry(studio.sessions["song"], "download")
        assert await studio.finish() == ["download"]
    asyncio.run(run())


def test_vocals_uploaded_after_a_failed_separation_are_used(uploads):
    studio = uploads
    Path(studio.main.UPLOAD_DIR, "song").mkdir()

    def fail():
        raise RuntimeError("out of memory")

    async def run():
        session = studio.add()
        assert await studio.finish() == FIRST_RUN
        studio.during["separate"] = fail
        studio.queue.retry(session, "separate")
        assert await studio.finish() == ["separate demucs"]
        await studio.main.upload_corrected_vocals("song", upload("vocals.wav"))
        assert studio.row()["steps"]["separate"]["state"] == "done"
        studio.queue.retry(session)
        assert "separate demucs" not in await studio.finish()
        assert studio.row()["state"] == "ready" and session["vocal_audio"].endswith("vocals.wav")
    asyncio.run(run())


def test_another_mix_renames_the_song_unless_its_names_are_kept(uploads):
    studio = uploads
    session = studio.sessions["song"] = {"id": "song", "artist": "Singer", "title": "Song", "song_confirmed": True}
    Path(studio.main.UPLOAD_DIR, "song").mkdir()

    def send(keep_names):
        answer = asyncio.run(studio.main.upload_mix_audio("song", upload(), keep_names=keep_names))
        return [answer[key] for key in ("artist", "title", "song_confirmed")]
    import inspect
    assert inspect.signature(studio.main.upload_mix_audio).parameters["keep_names"].default.default is False
    assert send(True) == ["Singer", "Song", True]
    session["artist"] = ""
    assert send(True) == ["", "Song", True]
    assert send(False) == ["", "found", False]   # as before
    session["title"] = ""   # nothing to keep: the file's names, to be confirmed
    assert send(True) == ["", "found", False]


@pytest.mark.parametrize("language2, passage, asked", [
    (None, None, [{"language": "pl"}]),                      # WhisperX's own passages, as before
    (None, 8, [{"language": "pl", "chunk_size": 8}]),
    ("en", None, [{"language": "pl", "chunk_size": 8}, {"language": "en", "chunk_size": 8}]),
    ("en", 12, [{"language": "pl", "chunk_size": 12}, {"language": "en", "chunk_size": 12}]),
])
def test_whisper_is_asked_for_the_songs_passage_length(studio, monkeypatch, language2, passage, asked):
    import sys
    import types
    main, calls = studio.main, []

    class Model:
        def transcribe(self, audio, batch_size, **options):
            calls.append(options)
            return {"segments": [{"text": " a line", "start": 0.0, "end": 1.0}], "language": options["language"]}
    fake = types.SimpleNamespace(load_audio=lambda path: [0.0], load_model=lambda *a, **k: Model(),
                                 load_align_model=lambda **k: (None, None), align=lambda *a, **k: {})
    monkeypatch.setitem(sys.modules, "whisperx", fake)
    monkeypatch.setitem(sys.modules, "torch", types.SimpleNamespace())
    monkeypatch.setattr(main, "_whisperx_model_cache", {})
    wait = asyncio.sleep
    monkeypatch.setattr(asyncio, "sleep", lambda seconds: wait(0.01))   # between the heartbeats
    vocals = studio.folder / "v.wav"
    vocals.write_bytes(b"v")
    session = studio.sessions["song"] = {"id": "song", "vocal_audio": str(vocals), "language": "pl", "language2": language2}
    settings = {"source": "whisper", **({"passage_seconds": passage} if passage else {})}
    assert asyncio.run(main._lyrics_for_queue(session, "whisper", settings)) == "a line"
    assert calls == asked


def test_a_passage_length_whisper_cannot_take_is_refused(studio):
    studio.sessions["song"] = {"id": "song"}
    with pytest.raises(HTTPException) as error:
        asyncio.run(studio.main.transcribe_stream("song", passage_seconds=60))
    assert error.value.status_code == 400


def test_the_lyrics_of_the_songs_own_chart(studio):
    async def run():
        session = studio.add()
        with pytest.raises(InvalidRetry, match="no chart"):
            studio.queue.plan_retry(session, "lyrics", {"lyrics": {"source": "chart"}})
        await studio.finish()
        session["result"]["ultrastar_content"] = "#BPM:300\n: 0 1 0 Cor\n: 1 1 0 rec\n: 2 1 0 ted \n- 4\n: 5 1 0 w no\n: 6 1 0 cy \nE\n"
        studio.queue.retry(session, "lyrics", {"lyrics": {"source": "chart"}}, replace_done=True)
        assert await studio.finish() == ["align ctc", "notes", "write"]   # neither LRCLIB nor the hyphenation
        assert session["lyrics"] == "Cor-rec-ted\nw‿no-cy"
        assert studio.row()["state"] == "ready" and studio.row()["steps"]["lyrics"]["settings"] == {"source": "chart"}
    asyncio.run(run())


def test_a_chart_without_words_is_not_taken_for_lyrics(studio):
    async def run():
        session = studio.add()
        await studio.finish()
        session["result"]["ultrastar_content"] = "#BPM:300\n: 0 1 0 ~\nE\n"
        studio.queue.retry(session, "lyrics", {"lyrics": {"source": "chart"}}, replace_done=True)
        await studio.finish()
        assert "no words" in studio.row()["error"]
    asyncio.run(run())


def test_the_row_says_which_song_lrclibs_lyrics_are_of(studio):
    async def run():
        session = studio.add()
        assert studio.row()["lyrics_match"] is None
        await studio.finish()
        assert studio.row()["lyrics_match"] == {"asked": session["title"], "found": "Other"}
        studio.queue.retry(session, "align", {}, replace_done=True)     # the lyrics stay, and so does this
        await studio.finish()
        assert studio.row()["lyrics_match"]["found"] == "Other"
        session["lyrics"] = "typed by the user"
        assert studio.row()["lyrics_match"] is None
        session["lyrics"] = ""
        studio.queue.retry(session, "lyrics", {"lyrics": {"source": "text", "text": "pas-ted"}}, replace_done=True)
        await studio.finish()
        assert studio.row()["state"] == "ready" and studio.row()["lyrics_match"] is None
    asyncio.run(run())


def test_a_finished_draft_says_how_sure_it_is(studio):
    async def run():
        session = studio.add()
        await studio.finish()
        rows = studio.row()["steps"]
        assert "quality" not in rows["notes"]
        assert rows["write"]["quality"] == session["steps"]["write"]["quality"]
        assert rows["write"]["quality"]["syllables"] == 1
        assert "quality" not in session["result"]
        json.dumps(session["steps"]["write"])     # it is saved with the session
    asyncio.run(run())


def test_a_song_is_finished_without_the_quality_notes_when_they_fail(studio, monkeypatch):
    from services import quality_notes
    def broken(*args):
        raise ZeroDivisionError("bug")
    monkeypatch.setattr(quality_notes, "quality_notes", broken)
    async def run():
        studio.add()
        await studio.finish()
        assert studio.row()["state"] == "ready" and "quality" not in studio.row()["steps"]["write"]
    asyncio.run(run())
