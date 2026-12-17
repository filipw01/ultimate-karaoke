"""What the autosave may do in the folder of a library song: the owner's files stay as they are. The real import, queue
and autosave code on a temporary library; only conversions and downloads are stubbed."""

import asyncio
import json
from pathlib import Path

import pytest

from services import song_autosave
from services.song_autosave import SongAutosave
from tests.unit.test_song_library import LibraryRequest, library, write_chart   # noqa: F401 (library is a fixture)

HEADERS = "#MP3:song.mp3\n#VOCALS:song [VOC].mp3\n#INSTRUMENTAL:song [INSTR].mp3\n#COVER:song [CO].jpg\n#VIDEO:song.mp4"
MEDIA = {"song.mp3": b"the owner's mix", "song [VOC].mp3": b"the owner's vocals", "song [INSTR].mp3": b"the owner's music",
         "song [CO].jpg": b"the owner's cover", "song.mp4": b"the owner's video"}


@pytest.fixture
def opened(library, monkeypatch, tmp_path):   # noqa: F811
    """A library song that was opened, and an autosave whose conversions write recognizable files."""
    import main
    folder = library / "Singer - Song"
    folder.mkdir()
    for name, content in MEDIA.items():
        (folder / name).write_bytes(content)
    write_chart(folder / "song.txt", HEADERS)
    converted = tmp_path / "converted.mp3"
    converted.write_bytes(b"encoded again")
    monkeypatch.setattr(song_autosave, "audio_for_export", lambda *_: (str(converted), False))
    monkeypatch.setattr(main, "_DATA_DIR", str(tmp_path))
    videos = []

    def prepare(*args):
        videos.append(args)
        path = Path(args[4], "video.mp4")
        path.write_bytes(b"video made again")
        return str(path)
    monkeypatch.setattr(song_autosave, "prepare_video", prepare)

    class Opened:
        chart, before, jobs = folder / "song.txt", snapshot(folder), videos
        settings = {"folder": str(library), "audio_format": "mp3", "video_height": 720}

        def open(self, root=library, chart="Singer - Song/song.txt"):
            answer = asyncio.run(main.open_library_chart(LibraryRequest(root, chart)))
            session_id = answer["session_id"] if isinstance(answer, dict) else json.loads(answer.body)["session_id"]
            self.session = main.sessions[session_id]
            return self.session

        def save(self):
            asyncio.run(_save(main, self.session))
            return snapshot(folder)
    song = Opened()
    song.folder = folder
    monkeypatch.setattr(main, "song_autosave", SongAutosave(lambda: song.settings, main.save_session, main._song_base,
                                                            lambda: None, lambda: None))
    song.open()
    return song


def snapshot(folder):
    return {p.name: p.read_bytes() for p in folder.iterdir()}


def headers(chart):
    return dict(line[1:].split(":", 1) for line in chart.read_text("utf-8").splitlines() if line.startswith("#"))


def test_saving_the_settings_leaves_a_library_song_that_was_only_opened(opened, library):   # noqa: F811
    import main

    async def run():
        await main.set_song_settings(LibraryRequest(library))
        assert not main.song_autosave.jobs
    asyncio.run(run())
    assert snapshot(opened.folder) == opened.before and "song_output" not in opened.session


@pytest.mark.parametrize("fields, scheduled", [
    ({"song_output": {"path": "x"}}, True),
    ({"processing_queue": {"state": "ready"}}, True),
    ({"library_chart": "x", "processing_queue": {"state": "ready"}}, True),
    ({"library_chart": "x", "processing_queue": {"state": "failed"}}, False),   # still the library's chart
    ({"library_chart": "x"}, False),
    ({}, False),
])
def test_saving_the_settings_writes_songs_with_an_output_and_generated_ones(library, monkeypatch, tmp_path, fields, scheduled):   # noqa: F811
    import main
    monkeypatch.setattr(main, "_DATA_DIR", str(tmp_path))
    main.sessions["s"] = {"id": "s", "result": {"ultrastar_content": "E"}, **fields}
    asked = []
    monkeypatch.setattr(main.song_autosave, "schedule", asked.append)
    asyncio.run(main.set_song_settings(LibraryRequest(library)))
    assert asked == ([main.sessions["s"]] if scheduled else [])


def test_an_edited_library_song_keeps_its_own_audio_and_video(opened):
    opened.session["result"]["ultrastar_content"] = opened.session["result"]["ultrastar_content"].replace("nuit", "jour")
    after = opened.save()
    assert b"jour" in after["song.txt"] and not opened.jobs
    assert {**after, "song.txt": None} == {**opened.before, "song.txt": None}   # nothing replaced, nothing added
    saved = headers(opened.chart)
    assert {tag: saved[tag] for tag in ("MP3", "VOCALS", "INSTRUMENTAL", "COVER", "VIDEO")} == {
        "MP3": "song.mp3", "VOCALS": "song [VOC].mp3", "INSTRUMENTAL": "song [INSTR].mp3", "COVER": "song [CO].jpg",
        "VIDEO": "song.mp4"}


def test_a_new_separation_of_a_library_song_gets_names_of_its_own(opened, tmp_path):
    for attempt in (b"new vocals", b"newer vocals"):   # the app's own file may be replaced
        stem = tmp_path / "separated.wav"
        stem.write_bytes(attempt)
        opened.session["vocal_audio"] = str(stem)
        after = opened.save()
        assert {name: after[name] for name in MEDIA} == MEDIA
        assert set(after) - set(opened.before) == {"song [VOC] (2).mp3"}
        assert headers(opened.chart)["VOCALS"] == "song [VOC] (2).mp3" and headers(opened.chart)["MP3"] == "song.mp3"


def test_another_video_and_no_video_leave_the_owners_video(opened):
    opened.session["song_video_url"] = "https://youtu.be/abcdefghijk"
    after = opened.save()
    assert {name: after[name] for name in MEDIA} == MEDIA
    assert after["song (2).mp4"] == b"video made again" and headers(opened.chart)["VIDEO"] == "song (2).mp4"
    opened.session["song_video_excluded"] = True
    after = opened.save()
    assert {name: after[name] for name in MEDIA} == MEDIA
    assert "song (2).mp4" not in after and "VIDEO" not in headers(opened.chart)


def test_a_session_from_before_this_record_replaces_nothing_either(opened):
    for key in ("library_files", "library_media", "library_folder"):
        opened.session.pop(key)
    after = opened.save()
    assert {name: after[name] for name in MEDIA} == MEDIA
    again = opened.save()
    assert again == after   # and doesn't pile up copies


def test_a_library_song_is_saved_where_it_was_opened_from(opened, library, tmp_path):   # noqa: F811
    for folder in (tmp_path / "another songs folder", None):
        if folder:
            folder.mkdir()
        opened.settings = {**opened.settings, "folder": str(folder or "")}
        edit = "other" if folder else "none"
        opened.session["result"]["ultrastar_content"] = f"#BPM:120\n: 0 2 60 {edit}\nE\n"
        opened.save()
        assert f" {edit}\n" in opened.chart.read_text("utf-8") and not opened.session.get("autosave_error")
        assert not folder or not list(folder.iterdir())
    # Opened again through another folder of the library
    opened.open(library.parent, "library/Singer - Song/song.txt")
    assert opened.session["library_folder"] == str(library.parent)


def test_the_queue_row_tells_where_the_song_came_from_and_that_saving_failed(opened, library):   # noqa: F811
    import main
    opened.session["processing_queue"] = {"state": "ready", "added": 1, "filename": "song.txt"}

    def row():
        return next(r for r in main.processing_queue.items() if r["id"] == opened.session["id"])
    main_sessions, main.processing_queue.sessions = main.processing_queue.sessions, main.sessions
    try:
        assert row()["library_chart"] == str(opened.chart) and row()["autosave_error"] is None
        moved = library.parent / "moved"
        library.rename(moved)
        asyncio.run(_save(main, opened.session))
        assert "unavailable" in row()["autosave_error"]
        main.sessions.clear()
        main.load_sessions()   # after a restart too
        opened.session = main.sessions[opened.session["id"]]
        assert "unavailable" in row()["autosave_error"]
        assert "unavailable" in main.song_autosave.status(opened.session)["error"]
        moved.rename(library)
        asyncio.run(_save(main, opened.session))
        assert row()["autosave_error"] is None
        opened.session.pop("library_chart")
        assert row()["library_chart"] is None
    finally:
        main.processing_queue.sessions = main_sessions


def test_an_unexpected_error_while_saving_is_shown_too(opened, monkeypatch):
    monkeypatch.setattr(song_autosave, "write_chart", lambda *_: 1 / 0)
    opened.session["result"]["ultrastar_content"] += "\n"
    opened.save()
    assert "division" in opened.session["autosave_error"]


async def _save(main, session):
    main.song_autosave.schedule(session)
    await _settle(main)


async def _settle(main):
    while any(job.get("writer") or job.get("video_job") for job in main.song_autosave.jobs.values()):
        await asyncio.sleep(.01)


@pytest.mark.parametrize("line_end", ["\n", "\r\n"])
def test_the_old_editor_opening_a_library_song_writes_nothing(opened, line_end):
    """It calls POST /api/song-output/{id} with an empty body when it opens a song."""
    import main
    messy = ("#TITLE:La nuit\n#ARTIST:Renée\n#MYOWN:kept by the owner\n#MP3:song.mp3\n#BPM:120,5\n#GAP:10,5\n\n"
             ": 0 2 0 la\n: 2 1 0  nuit\n- 3 4\nE\nnotes of the owner after the end\n").replace("\n", line_end)
    asyncio.run(main.delete_session_endpoint(opened.session["id"]))
    opened.chart.write_bytes(messy.encode("cp1252"))
    opened.open()
    before = snapshot(opened.folder)

    async def sync():
        await main.sync_song_output(opened.session["id"], OpenRequest({}))
        await _settle(main)
    asyncio.run(sync())
    assert snapshot(opened.folder) == before and not opened.jobs
    main.sessions.clear()
    main.load_sessions()   # opened again after a restart
    opened.open()
    asyncio.run(sync())
    assert snapshot(opened.folder) == before and not opened.jobs
    # A real change is written, and after it opening writes nothing again: not over the owner's own changes either.
    opened.session["result"]["ultrastar_content"] = opened.session["result"]["ultrastar_content"].replace("nuit", "jour")
    assert b"jour" in opened.save()["song.txt"]
    opened.chart.write_bytes(opened.chart.read_bytes() + b"later by hand")
    asyncio.run(sync())
    assert opened.chart.read_bytes().endswith(b"later by hand")


def test_choosing_a_video_for_an_unedited_library_song_is_a_change(opened):
    import main

    async def choose():
        await main.sync_song_output(opened.session["id"], OpenRequest(
            {"include_video": True, "video_url": "https://youtu.be/abcdefghijk", "video_gap": 1.5, "retry_video": True}))
        await _settle(main)
    asyncio.run(choose())
    assert headers(opened.chart)["VIDEO"] == "song (2).mp4" and headers(opened.chart)["VIDEOGAP"] == "1.5"


class OpenRequest(LibraryRequest):
    def __init__(self, body):
        super().__init__("")
        self.body = body
