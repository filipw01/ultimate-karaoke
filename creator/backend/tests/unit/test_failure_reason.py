"""Each cause has a code, and it is read from the sentence the engine really makes for it."""

import asyncio
import errno
import json
from unittest.mock import AsyncMock

import pytest

from services import downloads, song_autosave, youtube
from services.failure_reason import reason_of
from services.processing_queue import ProcessingQueue
from utils.error_handler import ServiceError, service_exception_handler


@pytest.mark.parametrize("stderr, reason", [
    ("ERROR: [youtube] fakeVideo01: Sign in to confirm you’re not a bot. Use --cookies-from-browser or --cookies", "bot"),
    ("ERROR: [youtube] fakeVideo01: Unable to download API page: HTTP Error 429: Too Many Requests", "bot"),
    ("ERROR: unable to download video data: HTTP Error 429: Too Many Requests", "bot"),
    ("ERROR: [youtube] fakeVideo01: Private video. Sign in if you've been granted access to this video", "private"),
    ("ERROR: [youtube] fakeVideo01: Join this channel to get access to members-only content", "private"),
    ("ERROR: [youtube] fakeVideo01: Sign in to confirm your age. This video may be inappropriate for some users.", "age"),
    ("ERROR: [youtube] fakeVideo01: Video unavailable. The uploader has not made this video available in your country", "country"),
    ("ERROR: [youtube] fakeVideo01: Video unavailable. This video contains content from SME, who has blocked it in your "
     "country on copyright grounds", "country"),
    ("ERROR: [youtube] fakeVideo01: Premieres in 3 hours", "live"),
    ("ERROR: [youtube] fakeVideo01: Video unavailable. This video has been removed by the uploader", "removed"),
    ("ERROR: [youtube] fakeVideo01: Unable to download API page: <urlopen error [Errno -3] Temporary failure in name "
     "resolution>", "offline"),
    ("ERROR: unable to write data: [Errno 28] No space left on device", "disk"),
    ("ERROR: [youtube] fakeVideo01: Something new", None),
])
def test_what_yt_dlp_says(stderr, reason):
    assert reason_of(str(youtube.explain(stderr))) == reason


def lyrics_error(found, **song):
    """What the queue says when a song's words can't be had."""
    session = {"id": "one", "artist": "Singer", "title": "Song", **song}
    queue = ProcessingQueue({}, None, None, AsyncMock(return_value=found), None, None)
    with pytest.raises(ValueError) as error:
        asyncio.run(queue._find_lyrics(session, {"source": "lrclib"}))
    return str(error.value)


def test_what_the_queue_says_of_words():
    assert reason_of(lyrics_error({"found": False})) == "no_words"
    assert reason_of(lyrics_error({"found": True, "text": " "})) == "no_words"
    assert reason_of(lyrics_error({}, artist="")) == "no_artist"


def test_what_the_lyrics_service_brings_about(monkeypatch):
    import main
    from services import lyrics_search
    for error in (lyrics_search.LyricsServiceBusy(), OSError("timed out")):
        def fails(*_, error=error):
            raise error
        monkeypatch.setattr(lyrics_search, "search", fails)
        with pytest.raises(ServiceError) as raised:
            asyncio.run(main.lyrics_search("none", "Singer", "Song"))
        assert reason_of(raised.value.detail) == "lyrics_service"


def test_what_the_songs_folder_says(tmp_path):
    with pytest.raises(ValueError) as gone:
        song_autosave.output_folder(tmp_path / "gone", "Song", "one")
    assert reason_of(str(gone.value)) == "folder"
    moved = tmp_path / "Song"
    moved.mkdir()
    with pytest.raises(ValueError) as changed:
        song_autosave.output_folder(tmp_path, "Song", "one", previous=str(moved))
    assert reason_of(str(changed.value)) == "folder"
    for number in (errno.ENOSPC, errno.EACCES, errno.EROFS):
        import os
        assert reason_of(str(OSError(number, os.strerror(number), "song.txt"))) == "disk"


def test_an_answer_and_the_queues_row_carry_the_code():
    needed = downloads.DownloadNeeded([{"name": "yt-dlp", "bytes": 36_000_000}])
    for error, reason in ((needed, "tools"), (ServiceError("YouTube search", "Something new"), None)):
        answer = json.loads(asyncio.run(service_exception_handler(None, error)).body)
        assert (answer["reason"], answer["detail"]) == (reason, error.detail)

    def row(**session):
        item = {"state": session.pop("state"), "added": 1, "filename": "Song", **session.pop("item", {})}
        return ProcessingQueue({"one": {"id": "one", "processing_queue": item, **session}}, *[None] * 5).items()[0]
    # As the sessions of 2026-12-19 have it, from before there was a code
    blocked = "YouTube asked to confirm this isn't a bot. Wait a while, then try again."
    assert row(state="failed", item={"error": blocked})["reason"] == "bot"
    assert row(state="failed", item={"error": "Something new"})["reason"] is None
    assert row(state="ready", autosave_error="[Errno 28] No space left on device")["reason"] == "disk"
    assert row(state="ready")["reason"] is None


def test_a_download_that_was_refused_is_asked_for_again_with_the_same_video():
    """The app's own retry sends no step and no settings."""
    asked = []

    async def run():
        async def download(session):
            asked.append(session["youtube_download_id"])
            if len(asked) == 1:
                raise youtube.explain("ERROR: Sign in to confirm you’re not a bot")
            session["original_audio"] = "mix.wav"
            raise RuntimeError("far enough")

        session = {"id": "one", "artist": "Singer", "title": "Song"}
        queue = ProcessingQueue({"one": session}, lambda _: None, None, None, None, None, download)
        queue.retry(session, "download", {"download": {"url": "https://www.youtube.com/watch?v=fakeVideo01"},
                                          "lyrics": {"source": "text", "text": "One"}})
        await queue.worker
        assert queue.items()[0]["reason"] == "bot"
        queue.retry(session)
        await queue.worker
        assert session["step_settings"]["lyrics"]["text"] == "One"
    asyncio.run(run())
    assert asked == ["fakeVideo01", "fakeVideo01"]
