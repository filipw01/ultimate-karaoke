"""Song tags and the draft status in the chart's #TAGS header (services/song_tags.py, docs/features/song-tags.md)."""

import asyncio
from pathlib import Path
from unittest.mock import Mock

import pytest
from fastapi import HTTPException

from services.processing_queue import ProcessingQueue
from services.song_tags import (carry_tags, parse_tags, song_tags, split_tags, tags_value, update_tags, with_tags,
                                without_draft)
from services.ultrastar import format_for_download, format_for_usdb

CHART = "#TITLE:Song\n#ARTIST:Singer\n#BPM:300\n#GAP:0\n: 0 4 60 hel\n: 5 4 62 lo \nE\n"


def run(coroutine):
    return asyncio.run(coroutine)


# ── Reading and writing #TAGS ────────────────────────────────────────────────

def test_tags_are_a_trimmed_comma_list_without_repeats():
    assert split_tags(" Christmas, party ,, christmas,Love   Songs ") == ["Christmas", "party", "Love Songs"]
    assert split_tags("Kids​\t, \x00") == ["Kids"]
    assert split_tags(None) == []


def test_draft_is_the_status_not_a_tag_whatever_its_case():
    assert parse_tags("Christmas, DRAFT, Party") == {"tags": ["Christmas", "Party"], "draft": True}
    assert parse_tags("Drafts") == {"tags": ["Drafts"], "draft": False}
    assert tags_value(["Christmas", "draft"], True) == "Draft, Christmas"
    assert tags_value([], False) == ""


def test_song_tags_come_from_the_first_tags_header():
    assert song_tags(CHART) == {"tags": [], "draft": False}
    assert song_tags("#tags:Draft,Christmas\r\n#TAGS:Other\n" + CHART) == {"tags": ["Christmas"], "draft": True}


def test_writing_tags_replaces_the_header_or_adds_one_after_the_last_header():
    added = with_tags(CHART, ["Christmas"], True)
    assert added.split("\n")[4] == "#TAGS:Draft, Christmas" and added.split("\n")[5].startswith(": 0")
    changed = with_tags("#TITLE:Song\n#TAGS:Draft\n#BPM:300\n#TAGS:Old\n: 0 4 60 a\nE", ["Party"], False)
    assert changed == "#TITLE:Song\n#TAGS:Party\n#BPM:300\n: 0 4 60 a\nE"
    assert with_tags(added, [], False) == CHART
    assert with_tags("#TITLE:Song\nE", ["Kids"], False) == "#TITLE:Song\n#TAGS:Kids\nE"


def test_a_header_that_already_says_the_same_is_left_as_written():
    chart = "#TITLE:Song\n#TAGS:Draft,christmas\n: 0 4 60 a\nE"
    assert with_tags(chart, ["christmas"], True) == chart
    assert with_tags(chart, ["christmas"], False) == "#TITLE:Song\n#TAGS:christmas\n: 0 4 60 a\nE"
    assert with_tags(chart, ["Christmas"], True) == "#TITLE:Song\n#TAGS:Draft, Christmas\n: 0 4 60 a\nE"   # respelt


def test_crlf_charts_stay_crlf():
    chart = "#TITLE:Song\r\n#BPM:300\r\n: 0 4 60 a\r\nE\r\n"
    assert with_tags(chart, ["Party"], True) == "#TITLE:Song\r\n#BPM:300\r\n#TAGS:Draft, Party\r\n: 0 4 60 a\r\nE\r\n"


def test_user_changes_set_tags_or_status_and_keep_the_rest():
    chart = with_tags(CHART, ["Christmas"], True)
    assert song_tags(update_tags(chart, {"draft": False})) == {"tags": ["Christmas"], "draft": False}
    assert song_tags(update_tags(chart, {"tags": ["Party", "draft"]})) == {"tags": ["Party"], "draft": True}
    for bad in ({"tags": "Party"}, {"tags": [1]}, {"draft": "yes"}):
        with pytest.raises(ValueError):
            update_tags(chart, bad)


def test_a_new_chart_of_the_song_keeps_its_tags():
    previous = with_tags(CHART, ["Christmas"], False)
    generated = carry_tags(CHART.replace("hel", "hal"), previous, draft=True)
    assert song_tags(generated) == {"tags": ["Christmas"], "draft": True}
    assert song_tags(carry_tags(CHART, None, draft=True)) == {"tags": [], "draft": True}
    # An edit or a backup keeps the status too; USDB's chart brings its own tags and isn't a draft
    assert song_tags(carry_tags(with_tags(CHART, ["Stale"], True), previous)) == {"tags": ["Christmas"], "draft": False}
    usdb = carry_tags(with_tags(CHART, ["Movie", "christmas"], False), with_tags(previous, ["Christmas"], True),
                      draft=False, merge=True)
    assert song_tags(usdb) == {"tags": ["Christmas", "Movie"], "draft": False}


def test_game_files_keep_draft_and_the_usdb_upload_does_not():
    chart = with_tags(CHART, ["Christmas"], True)
    assert "#TAGS:Draft, Christmas\r\n" in format_for_download(chart)
    usdb = format_for_usdb(chart, "abcdefghijk")
    assert "#TAGS:Christmas\r\n" in usdb and "Draft" not in usdb
    assert "#TAGS" not in format_for_usdb(with_tags(CHART, [], True), None)
    assert without_draft(CHART) == CHART


def test_song_library_lists_each_charts_tags(tmp_path):
    from services.song_library import list_charts
    (tmp_path / "A").mkdir()
    (tmp_path / "A" / "a.txt").write_text("#TITLE:A\n#ARTIST:X\n#BPM:300\n#TAGS:Draft, Christmas\n: 0 1 0 a\nE\n")
    (tmp_path / "B").mkdir()
    (tmp_path / "B" / "b.txt").write_text("#TITLE:B\n#ARTIST:X\n#BPM:300\n: 0 1 0 b\nE\n")
    charts = list_charts(str(tmp_path))
    assert [(c["title"], c["tags"], c["draft"]) for c in charts] == [("A", ["Christmas"], True), ("B", [], False)]


# ── The endpoints ────────────────────────────────────────────────────────────

class JsonRequest:
    def __init__(self, body=None, origin="tauri://localhost"):
        self.body = body if body is not None else {}
        self.headers = {"origin": origin, "content-type": "application/json"}

    async def json(self):
        return self.body


@pytest.fixture
def app(tmp_path, monkeypatch):
    import main

    for setting in ("UPLOAD_DIR", "SESSIONS_DIR", "DOWNLOADS_DIR"):
        directory = tmp_path / setting
        directory.mkdir()
        monkeypatch.setattr(main, setting, str(directory))
    monkeypatch.setattr(main, "_DATA_DIR", str(tmp_path))
    monkeypatch.setattr(main, "sessions", {})
    monkeypatch.setattr(main.song_autosave, "schedule", Mock())
    chart = with_tags(CHART, ["Christmas"], True)
    (tmp_path / "DOWNLOADS_DIR" / "song_s1.txt").write_text(chart, encoding="utf-8")
    main.sessions["s1"] = {
        "id": "s1", "artist": "Singer", "title": "Song", "status": "generated", "created_at": 1,
        "result": {"txt_file": "song_s1.txt", "bpm": 300, "gap_ms": 0, "syllable_timings": [],
                   "ultrastar_content": chart, "audio_duration": 30},
    }
    return main


def stored(app, session_id="s1"):
    result = app.sessions[session_id]["result"]
    on_disk = (Path(app.DOWNLOADS_DIR) / result["txt_file"]).read_text(encoding="utf-8")
    assert song_tags(on_disk) == song_tags(result["ultrastar_content"])
    return song_tags(result["ultrastar_content"])


def test_marking_done_and_editing_tags_rewrite_the_chart_and_its_song_folder(app):
    assert run(app.set_song_tags("s1", JsonRequest({"draft": False}))) == {"tags": ["Christmas"], "draft": False}
    assert stored(app) == {"tags": ["Christmas"], "draft": False}
    app.song_autosave.schedule.assert_called_with(app.sessions["s1"])
    assert run(app.set_song_tags("s1", JsonRequest({"tags": ["Christmas", "Party"]})))["tags"] == ["Christmas", "Party"]
    assert run(app.set_song_tags("s1", JsonRequest({"draft": True, "tags": []}))) == {"tags": [], "draft": True}
    assert "#TAGS:Draft\n" in app.sessions["s1"]["result"]["ultrastar_content"]
    session = run(app.list_all_sessions())["sessions"][0]
    assert (session["tags"], session["draft"]) == ([], True)


def test_tags_endpoint_checks_the_request(app):
    for session_id, request, status in (("s1", JsonRequest({"tags": "Party"}), 400),
                                        ("s1", JsonRequest(["Party"]), 400),
                                        ("missing", JsonRequest({"draft": False}), 404),
                                        ("s1", JsonRequest({"draft": False}, origin="https://other.invalid"), 403)):
        with pytest.raises(HTTPException) as error:
            run(app.set_song_tags(session_id, request))
        assert error.value.status_code == status
    assert stored(app) == {"tags": ["Christmas"], "draft": True}
    app.song_autosave.schedule.assert_not_called()


def test_an_editor_save_keeps_the_stored_tags_whatever_headers_it_sends(app):
    run(app.set_song_tags("s1", JsonRequest({"draft": False})))
    # The editor loaded the chart while it was still a draft: its headers would mark it as one again
    run(app.save_editor_state("s1", JsonRequest({
        "notes": [{"startBeat": 0, "duration": 4, "pitch": 60, "syllable": "hey "}], "bpm": 300, "gap_ms": 0,
        "extra_headers": [{"key": "TAGS", "value": "Draft, Old"}, {"key": "EDITION", "value": "Mine"}]})))
    content = app.sessions["s1"]["result"]["ultrastar_content"]
    assert content.count("#TAGS:") == 1 and ": 0 4 60 hey " in content
    assert stored(app) == {"tags": ["Christmas"], "draft": False}


def test_restoring_a_backup_keeps_the_songs_tags_and_status(app):
    from services.backup_service import create_backup
    backup = create_backup(app.SESSIONS_DIR, "s1", with_tags(CHART.replace("hel", "old"), ["Stale"], True))
    run(app.set_song_tags("s1", JsonRequest({"draft": False})))
    restored = run(app.backup_restore("s1", backup["ts"]))
    assert ": 0 4 60 old" in restored["ultrastar_content"]
    assert song_tags(restored["ultrastar_content"]) == {"tags": ["Christmas"], "draft": False}
    assert stored(app) == {"tags": ["Christmas"], "draft": False}


def test_usdb_chart_keeps_the_songs_tags_and_is_not_a_draft(app, monkeypatch):
    usdb_chart = "#ARTIST:Singer\n#TITLE:Song\n#BPM:150\n#GAP:1000\n#TAGS:Movie\n: 0 4 0 Shy\nE\n"
    monkeypatch.setattr(app, "_usdb_client", lambda: Mock(chart=lambda song_id: usdb_chart))
    run(app.usdb_apply("s1", JsonRequest({"song_id": 3})))
    assert stored(app) == {"tags": ["Christmas", "Movie"], "draft": False}
    from services.backup_service import list_backups, restore_backup
    backup, = list_backups(app.SESSIONS_DIR, "s1")
    assert song_tags(restore_backup(app.SESSIONS_DIR, "s1", backup["ts"]))["draft"]   # the generated chart


def _quiet_bpm_detection(monkeypatch):
    from services import bpm_detection
    monkeypatch.setattr(bpm_detection, "detect_bpm", Mock(return_value=120))
    monkeypatch.setattr(bpm_detection, "get_audio_duration", Mock(return_value=30))
    monkeypatch.setattr(bpm_detection, "detect_beat_phase", Mock(return_value=0))


def test_lyrics_only_and_empty_charts_are_drafts_that_keep_the_songs_tags(app, monkeypatch, tmp_path):
    _quiet_bpm_detection(monkeypatch)
    vocals = tmp_path / "vocals.wav"
    vocals.write_bytes(b"audio")
    session = app.sessions["s1"]
    session["vocal_audio"] = str(vocals)
    run(app.set_song_tags("s1", JsonRequest({"draft": False})))

    app.generate_lyrics_only("s1")
    assert stored(app) == {"tags": ["Christmas"], "draft": True}
    run(app.set_song_tags("s1", JsonRequest({"draft": False})))
    run(app.generate_empty("s1"))
    assert song_tags(session["result"]["ultrastar_content"]) == {"tags": ["Christmas"], "draft": True}


@pytest.mark.parametrize("names, expected", [
    ({"artist": "Singer", "title": "Song", "year": "1999"}, ["#TITLE:Song", "#ARTIST:Singer", "#YEAR:1999"]),
    ({"artist": "", "title": None}, ["#TITLE:Unknown", "#ARTIST:Unknown", "#YEAR:"]),
    ({}, ["#TITLE:Unknown", "#ARTIST:Unknown", "#YEAR:"]),
])
def test_an_empty_chart_has_the_names_of_the_project(app, monkeypatch, names, expected):
    _quiet_bpm_detection(monkeypatch)
    session = app.sessions["s1"]
    for key in ("artist", "title", "year"):
        session.pop(key, None)
    session.update(names)
    answer = run(app.generate_empty("s1"))
    lines = answer["ultrastar_preview"].split("\n")
    assert [line for line in lines if line.startswith(("#TITLE", "#ARTIST", "#YEAR"))] == expected
    assert session["result"]["ultrastar_content"] == answer["ultrastar_preview"]


def test_the_first_save_of_an_empty_chart_keeps_the_credits_of_the_project(app, monkeypatch):
    """A library song made again whose lyrics failed, then written by hand: the editor sends back the tags it was given."""
    _quiet_bpm_detection(monkeypatch)
    session, credits = app.sessions["s1"], {"genre": "Pop", "year": "1999", "edition": "SingStar", "creator": "Somebody"}
    session.update(credits)
    chart = run(app.generate_empty("s1"))["ultrastar_preview"]
    sent = [dict(zip(("key", "value"), line[1:].split(":", 1))) for line in chart.split("\n") if line.startswith("#")]
    run(app.save_editor_state("s1", JsonRequest({
        "notes": [{"startBeat": 0, "duration": 4, "pitch": 60, "syllable": "la"}], "bpm": 120, "gap_ms": 0,
        "extra_headers": [h for h in sent if h["key"] not in ("TITLE", "ARTIST", "LANGUAGE", "TAGS", "BPM", "GAP")]})))
    assert {field: session.get(field) for field in credits} == credits
    for field in ("genre", "edition", "creator"):
        session.pop(field)
    chart = run(app.generate_empty("s1"))["ultrastar_preview"]
    assert not any(tag in chart for tag in ("#GENRE", "#EDITION", "#CREATOR"))   # no empty tags for what isn't known


def test_generated_chart_is_a_draft_and_regenerating_keeps_the_songs_tags(app, monkeypatch, tmp_path):
    from services import (alignment_whisper, midi_export, note_pipeline, pitch_detection, syllable_alignment)
    _quiet_bpm_detection(monkeypatch)
    from services import bpm_detection
    monkeypatch.setattr(bpm_detection, "refine_bpm", lambda timings, gap, bpm: bpm)
    timings = [{"syllable": "hel", "start": 1.0, "end": 1.4, "confidence": 0.9, "method": "ctc"},
               {"syllable": "lo ", "start": 1.5, "end": 2.0, "confidence": 0.9, "method": "ctc"}]
    monkeypatch.setattr(pitch_detection, "detect_pitches", Mock(return_value={"method": "FCPE"}))
    monkeypatch.setattr(pitch_detection, "syllable_pitches", lambda data, syllables: [60] * len(syllables))
    monkeypatch.setattr(syllable_alignment, "align_syllables", lambda *a, **k: ([dict(t) for t in timings], "ctc"))
    monkeypatch.setattr(note_pipeline, "build_notes", lambda path, syllables, *a, **k: (syllables, {"game_found": 0}))
    monkeypatch.setattr(midi_export, "generate_midi", Mock())
    assert alignment_whisper.parse_lyrics("hel-lo")
    vocals = tmp_path / "vocals.wav"
    vocals.write_bytes(b"audio")
    session = app.sessions["s1"]
    session.update(vocal_audio=str(vocals), lyrics="hel-lo")
    del session["result"]

    app.generate_ultrastar_files("s1")
    assert stored(app) == {"tags": [], "draft": True}
    run(app.set_song_tags("s1", JsonRequest({"draft": False, "tags": ["Christmas"]})))
    app.generate_ultrastar_files("s1")
    assert stored(app) == {"tags": ["Christmas"], "draft": True}


# ── The processing queue ─────────────────────────────────────────────────────

def test_queue_publishes_each_finished_chart_but_not_a_failed_song():
    sessions = {
        'ok': {'id': 'ok', 'processing_queue': {'state': 'generating', 'added': 1}, 'vocal_audio': 'v.wav', 'lyrics': 'a'},
        'bad': {'id': 'bad', 'processing_queue': {'state': 'generating', 'added': 2}, 'vocal_audio': 'v.wav', 'lyrics': 'a'},
        'done': {'id': 'done', 'processing_queue': {'state': 'generating', 'added': 3},
                 'result': {'ultrastar_content': '#TAGS:Draft\nE'}},
    }

    def generate(sid):
        if sid == 'bad':
            raise RuntimeError('No vocals')
        sessions[sid]['result'] = {'ultrastar_content': with_tags(CHART, [], True)}

    publish = Mock()
    queue = ProcessingQueue(sessions, Mock(), None, None, None, generate, publish=publish)

    async def drain():
        queue.start()
        await queue.worker

    run(drain())
    assert [call.args[0]['id'] for call in publish.call_args_list] == ['ok', 'done']
    rows = {row['id']: row for row in queue.items()}
    assert (rows['ok']['state'], rows['ok']['draft'], rows['ok']['tags']) == ('ready', True, [])
    assert rows['bad']['state'] == 'failed' and rows['bad']['draft'] is False


def test_the_app_queue_publishes_to_the_songs_folder_autosave():
    import main
    assert main.processing_queue.publish == main.song_autosave.schedule


def test_a_queued_song_lands_in_the_songs_folder_as_a_draft(app, monkeypatch, tmp_path):
    from services import song_autosave
    from services.song_autosave import SongAutosave
    _quiet_bpm_detection(monkeypatch)
    monkeypatch.setattr(song_autosave, "audio_for_export", lambda path, *_: (str(path), False))
    songs = tmp_path / "Songs"
    songs.mkdir()
    settings = {"folder": "", "audio_format": "mp3", "video_height": 720}
    writer = SongAutosave(lambda: settings, app.save_session, app._song_base, None, lambda: None)
    vocals = tmp_path / "vocals.wav"
    vocals.write_bytes(b"audio")
    queue = ProcessingQueue(app.sessions, app.save_session, None, None, None, app.generate_lyrics_only,
                            publish=writer.schedule)

    def add(sid, title, added):
        app.sessions[sid] = {"id": sid, "artist": "Singer", "title": title, "vocal_audio": str(vocals),
                             "lyrics": "a", "song_video_excluded": True, "created_at": added,
                             "processing_queue": {"state": "generating", "added": added}}

    async def drain():
        queue.start()
        await queue.worker
        for job in list(writer.jobs.values()):
            if job.get("writer"):
                await job["writer"]

    add("q1", "First", 1)
    run(drain())
    assert app.sessions["q1"]["result"] and not any(songs.iterdir())   # no songs folder set: nothing is written

    settings["folder"] = str(songs)
    add("q2", "Second", 2)
    run(drain())
    chart = songs / "Singer - Second" / "Singer - Second.txt"
    assert b"#TAGS:Draft\r\n" in chart.read_bytes()   # the game-ready file (CRLF)
    assert (chart.parent / "Singer - Second [VOC].wav").read_bytes() == b"audio"
    rows = {row["id"]: row for row in queue.items()}
    assert (rows["q2"]["state"], rows["q2"]["song_path"], rows["q2"]["draft"]) == ("ready", str(chart), True)
    assert rows["q1"]["song_path"] is None


def test_genre_and_creator_typed_in_the_editor_survive_its_save(app):
    # They used to be rewritten from the session right after the save (docs/plans/backlog.md, now fixed)
    app.sessions["s1"]["genre"] = "Rock"
    run(app.save_editor_state("s1", JsonRequest({
        "notes": [{"startBeat": 0, "duration": 4, "pitch": 60, "syllable": "hey "}], "bpm": 300, "gap_ms": 0,
        "extra_headers": [{"key": "GENRE", "value": "Pop, Christmas"}, {"key": "CREATOR", "value": "me"}]})))
    session = app.sessions["s1"]
    content = session["result"]["ultrastar_content"]
    assert (session.get("genre"), session.get("creator")) == ("Pop, Christmas", "me")
    assert "#GENRE:Pop, Christmas" in content and "#CREATOR:me" in content and "#GENRE:Rock" not in content
