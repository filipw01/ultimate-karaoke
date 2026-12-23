import asyncio
from pathlib import Path
from unittest.mock import Mock

import pytest

from services import song_autosave
from services.song_autosave import SongAutosave, output_folder, read_settings, write_settings
from services.youtube import video_format


def test_settings_persist_the_video_quality_and_existing_folder(tmp_path):
    path = tmp_path / "settings.json"
    assert read_settings(path)["video_height"] == 720
    new = write_settings(path, {"folder": str(tmp_path), "video_height": 360, "audio_format": "ogg"})
    assert new == read_settings(path)
    with pytest.raises(ValueError, match="supported"):
        write_settings(path, {"video_height": 1440})


def test_every_youtube_format_fallback_respects_the_quality_cap():
    formats = video_format(480).split("/")
    assert formats and all("[height<=480]" in choice for choice in formats)


def test_video_discovery_prefers_an_official_music_video_and_requires_matching_metadata():
    youtube = Mock()
    youtube.search.return_value = [
        {"url": "https://youtu.be/abcdefghijk", "title": "Singer - Song (Lyrics)",
         "song": {"artist": "Singer", "title": "Song"}},
        {"url": "https://youtu.be/abcdefghij2", "title": "Another Song (Official Music Video)",
         "song": {"artist": "Singer", "title": "Another Song"}},
        {"url": "https://youtu.be/abcdefghij3", "title": "Singer - Song (Official Music Video)",
         "song": {"artist": "Singer", "title": "Song"}},
    ]
    assert song_autosave.find_video(youtube, "Singer", "Song") == "abcdefghij3"
    with pytest.raises(ValueError, match="No matching music video"):
        song_autosave.find_video(youtube, "Singer", "Unknown Song")


def test_same_title_uses_new_folder_and_never_replaces_unowned_chart(tmp_path):
    existing = tmp_path / "Artist - Song"
    existing.mkdir()
    original = existing / "original.txt"
    original.write_text("outside chart")
    output = output_folder(tmp_path, existing.name, "new-session")
    assert output.name == "Artist - Song (2)"
    assert original.read_text() == "outside chart"
    assert output_folder("", "", "new-session", output) == output
    with pytest.raises(ValueError, match="moved or changed"):
        output_folder("", "", "another-session", output)


def test_a_song_folder_from_before_keeps_its_file_and_its_session(tmp_path):
    folder = tmp_path / "Artist - Song"
    folder.mkdir()
    (folder / ".ultrastar-creator").write_text("session")
    assert output_folder("", "", "session", folder) == folder
    with pytest.raises(ValueError, match="moved or changed"):
        output_folder("", "", "another-session", folder)
    assert [path.name for path in folder.iterdir()] == [".ultrastar-creator"]
    assert [path.name for path in output_folder(tmp_path, "New", "session").iterdir()] == [".ultimate-karaoke"]


def test_library_chart_autosaves_in_its_existing_song_directory(tmp_path, monkeypatch):
    library = tmp_path / "Songs"
    song_dir = library / "Existing Song"
    song_dir.mkdir(parents=True)
    chart = song_dir / "Existing Song.txt"
    chart.write_text("old chart", encoding="utf-8")
    monkeypatch.setattr(song_autosave, "audio_for_export", lambda path, *_: (str(path), False))
    session = {
        "id": "library-session", "library_chart": str(chart), "song_video_excluded": True,
        "artist": "Artist", "title": "Different Display Name",
        "result": {"ultrastar_content": "#BPM:128\n: 0 2 60 hello\nE\n"},
    }
    writer = SongAutosave(lambda: {"folder": str(library), "audio_format": "mp3", "video_height": 720},
                          Mock(), lambda song: f"{song['artist']} - {song['title']}", None, lambda: None,
                          lambda: tmp_path / "originals")

    async def save():
        writer.schedule(session)
        await writer.jobs[session["id"]]["writer"]

    asyncio.run(save())

    assert Path(writer.status(session)["path"]) == chart
    assert "#BPM:128" in chart.read_text(encoding="utf-8")
    assert not (library / "Artist - Different Display Name").exists()


def test_chart_is_saved_before_video_and_edits_do_not_reencode_audio(tmp_path, monkeypatch):
    folder = tmp_path / "songs"
    folder.mkdir()
    audio = tmp_path / "mix.mp3"
    audio.write_bytes(b"mp3 data")
    settings = {"folder": str(folder), "audio_format": "mp3", "video_height": 480}
    session = {
        "id": "session", "youtube_url": "https://youtu.be/abcdefghijk", "original_audio": str(audio),
        "video_gap": 1.5, "result": {"ultrastar_content": "#BPM:120\n#GAP:0\n: 0 4 60 hello\nE\n"},
    }
    convert = Mock(return_value=(str(audio), False))
    monkeypatch.setattr(song_autosave, "audio_for_export", convert)
    writes = SongAutosave(lambda: settings, Mock(), lambda _: "Artist - Song", None, lambda: None)
    prepared = asyncio.Event()
    release = None

    async def verify():
        nonlocal release
        from threading import Event
        release = Event()
        loop = asyncio.get_running_loop()

        def video(_youtube, _ffmpeg, prefs, _session, work, _cancelled):
            assert prefs["video_height"] == 480
            loop.call_soon_threadsafe(prepared.set)
            assert release.wait(5)
            path = Path(work) / "video.mp4"
            path.write_bytes(b"video")
            return str(path)

        monkeypatch.setattr(song_autosave, "prepare_video", video)
        writes.schedule(session)
        await asyncio.wait_for(prepared.wait(), 5)
        entry = writes.jobs[session["id"]]
        chart = Path(writes.status(session)["path"])
        assert "#MP3:Artist - Song.mp3" in chart.read_text()
        assert "#VIDEO:" not in chart.read_text()

        session["result"]["ultrastar_content"] = "#BPM:120\n#GAP:0\n: 1 4 60 updated\nE\n"
        writes.schedule(session)
        await entry["writer"]
        assert "updated" in chart.read_text()
        convert.assert_called_once()
        release.set()
        for _ in range(50):
            if "#VIDEO:Artist - Song.mp4" in chart.read_text():
                break
            await asyncio.sleep(.01)
        assert "#VIDEO:Artist - Song.mp4" in chart.read_text()
        assert "#VIDEOGAP:1.5" in chart.read_text()
        assert (chart.parent / "Artist - Song.mp4").read_bytes() == b"video"

        session["song_video_excluded"] = True
        writes.schedule(session)
        await entry["writer"]
        assert "#VIDEO:" not in chart.read_text()
        assert "#VIDEOGAP:" not in chart.read_text()
        assert not (chart.parent / "Artist - Song.mp4").exists()
        convert.assert_called_once()

    asyncio.run(verify())


def test_separated_instrumental_is_saved_with_its_chart_reference(tmp_path, monkeypatch):
    folder = tmp_path / "songs"
    folder.mkdir()
    assets = {}
    for key, filename, content in (
        ("original_audio", "mix.mp3", b"mix"),
        ("vocal_audio", "vocals.wav", b"vocals"),
        ("instrumental_audio", "no_vocals.wav", b"instrumental"),
    ):
        path = tmp_path / filename
        path.write_bytes(content)
        assets[key] = str(path)

    monkeypatch.setattr(song_autosave, "audio_for_export", lambda path, *_: (str(path), False))
    session = {
        "id": "separated-song", "artist": "Singer", "title": "Song",
        "song_video_excluded": True, **assets,
        "result": {"ultrastar_content": "#BPM:120\n#GAP:0\n: 0 2 60 hello\nE\n"},
    }
    writer = SongAutosave(lambda: {"folder": str(folder), "audio_format": "mp3", "video_height": 720},
                          Mock(), lambda song: f"{song['artist']} - {song['title']}", None, lambda: None)

    async def save():
        writer.schedule(session)
        await writer.jobs[session["id"]]["writer"]

    asyncio.run(save())

    output = Path(writer.status(session)["path"]).parent
    chart = (output / "Singer - Song.txt").read_text(encoding="utf-8")
    assert (output / "Singer - Song [INSTR].wav").read_bytes() == b"instrumental"
    assert "#INSTRUMENTAL:Singer - Song [INSTR].wav" in chart
