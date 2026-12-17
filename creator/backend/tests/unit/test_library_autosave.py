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
                                                            lambda: None, lambda: None,
                                                            lambda: tmp_path / "originals"))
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
    monkeypatch.setattr(song_autosave, "write_library_chart", lambda *_: 1 / 0)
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


# What somebody typed into the file, and what the app can't read
TYPED = """﻿#TITLE:La nuit
#ARTIST:Renée
#LANGUAGE:Polish, German, Russian
#GENRE:Pop
#GENRE:Chanson
#EDITION:
#MP3:song.us3
#VOCALS:song [VOC].mp3
#COVER:gone [CO].jpg
#BACKGROUND:SONG [co].jpg
#VIDEO:gone.mpg
#VIDEOGAP:-1,5
#RESOLUTION:16
#FIXER:asb
#NOTESGAP:0
#START:-0,4
##VIDEO:other.avi
#BPM:110,965
#GAP:15327,82
: -2 3 14 See
: 4 3 16  the

* 8 3 18  stone's
- 12 14
: 14 1 2 Oh
: 16 1 2 ~-
: 18 2 2 oh
B 20 130
: 22 2 2  yeah
E
Made by somebody
#COMMENT:below the end
"""


def replace_chart(opened, text, name="song.txt"):
    import main
    asyncio.run(main.delete_session_endpoint(opened.session["id"]))
    opened.chart.unlink()
    (opened.folder / "song.mp3").rename(opened.folder / "song.us3")
    opened.chart = opened.folder / name
    opened.chart.write_bytes(text.replace("\n", "\r\n").encode("utf-8"))
    opened.before = snapshot(opened.folder)
    return opened.open(chart=f"Singer - Song/{name}")


def edit(opened, change=None, bpm=None, gap=None, tags=None):
    """Save from the editor as the app does: every note, the exact tempo, and the tags it has no field for."""
    import main
    result = opened.session["result"]
    notes, extra, singer = [], [], None
    for line in result["ultrastar_content"].split("\n"):
        if line == "E":
            break
        if line.startswith("P"):
            singer = int(line[1:])
        elif line.startswith("- "):
            notes.append({"type": "break", "startBeat": int(line.split()[1]), "singer": singer})
        elif line[:2] in (": ", "* "):
            start, length, pitch, text = line[2:].split(" ", 3)
            notes.append({"startBeat": int(start), "duration": int(length), "pitch": int(pitch), "syllable": text,
                          "isGolden": line[0] == "*", "singer": singer})
        elif line.startswith("#") and line.index(":") > 1:
            key, value = line[1:].split(":", 1)
            if key not in {"TITLE", "ARTIST", "LANGUAGE", "TAGS", "BPM", "GAP", "START", "END"}:
                extra.append({"key": key, "value": value})
    if change:
        change(notes)
    body = {"notes": notes, "bpm": bpm or result["bpm"], "gap_ms": result["gap_ms"] if gap is None else gap,
            "extra_headers": tags(extra) if tags else extra}

    async def run():
        await main.save_editor_state(opened.session["id"], OpenRequest(body))
        await _settle(main)
    asyncio.run(run())
    assert not opened.session.get("autosave_error")
    return snapshot(opened.folder)


def lines_changed(opened):
    before = opened.before[opened.chart.name].decode("utf-8").split("\r\n")
    after = opened.chart.read_bytes().decode("utf-8").split("\r\n")
    return [line for line in before if line not in after], [line for line in after if line not in before]


def higher(notes):
    notes[2]["pitch"] += 1


def test_an_edit_changes_one_note_and_nothing_else_in_the_file(opened):
    replace_chart(opened, TYPED)
    assert opened.session["original_audio"] and opened.session["video_gap"] == -1.5
    after = edit(opened, higher)
    gone, new = lines_changed(opened)
    assert gone == ["* 8 3 18  stone's"] and [line.split() for line in new] == [["*", "8", "3", "19", "stone's"]]
    assert len(after["song.txt"].splitlines()) == len(opened.before["song.txt"].splitlines())
    assert not opened.jobs   # nobody asked for a video
    assert {**after, "song.txt": None} == {**opened.before, "song.txt": None}


def test_only_what_the_user_changes_is_replaced(opened):
    replace_chart(opened, TYPED)
    edit(opened, bpm=120, gap=15000, tags=lambda extra: [
        *({**h, "value": "Rock"} if h["key"] == "GENRE" else h for h in extra if h["key"] != "FIXER"),
        {"key": "YEAR", "value": "1999"}])
    gone, new = lines_changed(opened)
    assert sorted(gone) == sorted(["#GENRE:Pop", "#GENRE:Chanson", "#FIXER:asb", "#BPM:110,965", "#GAP:15327,82"])
    assert sorted(set(new)) == sorted(["#GENRE:Rock", "#BPM:120", "#GAP:15000", "#YEAR:1999"])
    edit(opened)   # what was taken out stays out
    assert "#FIXER" not in opened.chart.read_text("utf-8")


def test_the_version_before_the_app_wrote_is_kept_for_good(opened, tmp_path):
    import main
    replace_chart(opened, TYPED)
    original = opened.chart.read_bytes()
    assert not (tmp_path / "originals").exists()   # opening alone needs no copy
    edit(opened, higher)
    edit(opened, higher)
    copies = list((tmp_path / "originals").glob("*.txt"))
    assert [copy.read_bytes() for copy in copies] == [original]
    by_hand = opened.chart.read_bytes().replace(b"#RESOLUTION:16", b"#RESOLUTION:32\r\n#CREDIT:by hand")
    opened.chart.write_bytes(by_hand)
    edit(opened, higher)
    assert b"#CREDIT:by hand" in opened.chart.read_bytes()
    assert {copy.read_bytes() for copy in (tmp_path / "originals").glob("*.txt")} == {original, by_hand}
    asyncio.run(main.delete_session_endpoint(opened.session["id"]))
    assert len(list((tmp_path / "originals").glob("*.txt"))) == 2
    index = [json.loads(line) for line in (tmp_path / "originals" / "index.jsonl").read_text("utf-8").splitlines()]
    assert [row["chart"] for row in index] == [str(opened.chart)] * 2


def test_without_a_copy_of_the_original_nothing_is_written(opened, tmp_path):
    (tmp_path / "originals").write_text("in the way")
    opened.session["result"]["ultrastar_content"] = opened.session["result"]["ultrastar_content"].replace("nuit", "jour")
    assert opened.save() == opened.before and opened.session["autosave_error"]


def test_a_chart_named_txt_in_capitals_is_the_file_that_is_written(opened):
    replace_chart(opened, TYPED, "TXT.TXT")
    after = edit(opened, higher)
    assert set(after) == set(opened.before) and after["TXT.TXT"] != opened.before["TXT.TXT"]
    assert opened.session["song_output"]["path"] == str(opened.chart)


def test_pictures_the_user_changes_or_removes_are_changed_in_the_file(opened, tmp_path):
    cover = tmp_path / "new.png"
    cover.write_bytes(b"new cover")
    opened.session["cover_file"] = str(cover)
    opened.save()
    assert headers(opened.chart)["COVER"] == "song [CO].png"
    opened.session["cover_file"] = None
    after = opened.save()
    assert "COVER" not in headers(opened.chart) and after["song [CO].jpg"] == MEDIA["song [CO].jpg"]


def test_a_video_is_looked_for_only_when_asked(opened):
    import main
    replace_chart(opened, TYPED)

    async def ask():
        await main.sync_song_output(opened.session["id"], OpenRequest({"include_video": True, "video_gap": 0, "retry_video": True}))
        await _settle(main)
    edit(opened, higher)
    assert not opened.jobs and headers(opened.chart)["VIDEO"] == "gone.mpg"
    asyncio.run(ask())
    assert len(opened.jobs) == 1 and headers(opened.chart)["VIDEO"] == "song (2).mp4"
    assert "VIDEOGAP" not in headers(opened.chart)


def originals(opened, library):   # noqa: F811
    import main
    return asyncio.run(main.list_library_originals(str(library), f"Singer - Song/{opened.chart.name}"))


def restore(opened, library, copy):   # noqa: F811
    import main
    return asyncio.run(main.restore_library_original(OpenRequest(
        {"folder": str(library), "chart": f"Singer - Song/{opened.chart.name}", "copy": copy})))


@pytest.fixture
def kept(opened, monkeypatch, tmp_path):
    import main
    monkeypatch.setattr(main, "_library_originals", lambda: str(tmp_path / "originals"))
    return opened


def test_the_original_chart_comes_back_and_the_edited_one_is_kept(kept, library, tmp_path):   # noqa: F811
    replace_chart(kept, TYPED)
    sid = kept.session["id"]
    assert originals(kept, library) == {"originals": [], "session_id": sid}
    cover = tmp_path / "new.png"
    cover.write_bytes(b"new cover")
    kept.session["cover_file"] = str(cover)
    edit(kept, higher, bpm=120, tags=lambda extra: [h for h in extra if h["key"] != "FIXER"])
    edited = kept.chart.read_bytes()
    [original] = originals(kept, library)["originals"]
    assert not original["current"] and original["bytes"] == len(kept.before["song.txt"])

    answer = restore(kept, library, original["copy"])
    assert kept.chart.read_bytes() == kept.before["song.txt"] and answer["session_id"] == sid
    assert [row["current"] for row in answer["originals"]] == [False, True]
    result = kept.session["result"]
    assert result["bpm"] == 110.965 and "8 3 78  stone" in result["ultrastar_content"] and not kept.session.get("cover_file")
    assert kept.save()["song.txt"] == kept.before["song.txt"]   # opening it again writes nothing
    edit(kept, higher)   # and the next edit starts from the restored file
    assert b"#FIXER:asb" in kept.chart.read_bytes() and b"#BPM:110,965" in kept.chart.read_bytes()
    restore(kept, library, next(r["copy"] for r in originals(kept, library)["originals"]
                                if (tmp_path / "originals" / r["copy"]).read_bytes() == edited))
    assert kept.chart.read_bytes() == edited and headers(kept.chart)["COVER"] == "song [CO].png"
    assert kept.session["result"]["bpm"] == 120 and Path(kept.session["cover_file"]).read_bytes() == b"new cover"


def test_a_chart_whose_project_was_deleted_can_be_restored(kept, library):   # noqa: F811
    import main
    replace_chart(kept, TYPED)
    edit(kept, higher)
    asyncio.run(main.delete_session_endpoint(kept.session["id"]))
    rows = originals(kept, library)
    assert rows["session_id"] is None
    assert restore(kept, library, rows["originals"][0]["copy"])["session_id"] is None
    assert kept.chart.read_bytes() == kept.before["song.txt"]


def test_what_cannot_be_restored_changes_nothing(kept, library, tmp_path):   # noqa: F811
    from fastapi import HTTPException
    replace_chart(kept, TYPED)
    edit(kept, higher)
    [row] = originals(kept, library)["originals"]
    edited = kept.chart.read_bytes()
    (tmp_path / "originals" / "other.txt").write_text("of another song")
    for copy in ("other.txt", "../song.txt", ""):
        with pytest.raises(HTTPException) as refused:
            restore(kept, library, copy)
        assert refused.value.status_code == 404
    kept.session["processing_queue"] = {"state": "generating"}
    with pytest.raises(HTTPException) as refused:
        restore(kept, library, row["copy"])
    assert refused.value.status_code == 409 and kept.chart.read_bytes() == edited


DUET = """#TITLE:Both
#ARTIST:Renée
#MP3:song.us3
#DUETSINGERP1:Renée
#DUETSINGERP2:Paul
#MEDLEYSTARTBEAT:2
#MEDLEYENDBEAT:8
#BPM:200
#GAP:100
P1
: 0 2 0 a
: 2 2 0 b
P2
: 4 2 0 c
E
"""


def test_a_duet_keeps_its_medley_and_the_names_of_its_singers(opened):
    replace_chart(opened, DUET)
    edit(opened, higher)
    assert lines_changed(opened) == ([": 4 2 0 c"], [": 4 2 1 c"])


def test_a_chart_with_beats_per_line_is_read_and_saved_with_beats_of_the_song(opened):
    relative = (DUET.split("P1\n")[0].replace("#DUETSINGERP1:Renée\n#DUETSINGERP2:Paul\n", "#RELATIVE:yes\n")
                + ": 0 2 5 one\n: 3 2 5  two\n- 6 10\n: 0 2 5 three\n- 4 8\n: 1 2 5 four\nE\n")
    session = replace_chart(opened, relative)
    assert ": 10 2 65 three\n- 14\n: 19 2 65 four" in session["result"]["ultrastar_content"]
    assert opened.save() == opened.before
    edit(opened, lambda notes: notes[3].update(pitch=66))
    text = opened.chart.read_bytes().decode()
    assert "RELATIVE" not in text
    assert "\r\n".join([": 0 2 5 one", ": 3 2 5  two", "- 6", ": 10 2 6 three", "- 14", ": 19 2 5 four", "E"]) in text


class OpenRequest(LibraryRequest):
    def __init__(self, body):
        super().__init__("")
        self.body = body
