"""`--ask-before-downloads`: nothing is fetched without a yes, and the one who can say it learns what is needed."""

import asyncio
import json
import sys
import types
from pathlib import Path

import pytest
from fastapi import HTTPException

import main as app
from services import downloads, model_store
from services.downloads import DownloadNeeded
from tests.unit.test_processing_retry import FIRST_RUN, request, studio   # noqa: F401 (studio is a fixture)
from utils import app_paths


@pytest.fixture
def empty(tmp_path, monkeypatch):
    """A computer with nothing downloaded."""
    monkeypatch.setattr(downloads, "_hf_hub", lambda: str(tmp_path / "hub"))
    monkeypatch.setenv("TORCH_HOME", str(tmp_path / "torch"))
    monkeypatch.setattr(downloads, "sentence_data", lambda: downloads._entry("punkt_tab", "p", "u", "https://x", 1, "l", False))
    monkeypatch.setattr(model_store, "MODELS_DIR", str(tmp_path / "models"))
    monkeypatch.setattr(app, "MODELS_DIR", str(tmp_path / "models"))
    monkeypatch.setattr(app, "TOOLS_DIR", str(tmp_path / "tools"))
    return tmp_path


@pytest.fixture
def asking(empty, monkeypatch):
    monkeypatch.setattr(downloads, "asking", True)
    return empty


async def first_run(studio, **fields):   # noqa: F811
    studio.add(**fields)
    return await studio.finish()


async def retry(studio, step=None, settings=None):   # noqa: F811
    studio.queue.retry(studio.sessions["song"], step, settings, replace_done=True)
    return await studio.finish()


def ids(entries):
    return [entry["id"] for entry in entries]


def everything_but(monkeypatch, *missing):
    """All is here except these."""
    real = downloads._entry
    monkeypatch.setattr(downloads, "_entry", lambda id, *a, **k: {**real(id, *a, **k), "installed": id not in missing})
    monkeypatch.setattr(downloads, "sentence_data", lambda: downloads._entry("punkt_tab", "p", "u", "https://x", 1, "l", True))


def test_it_is_off_unless_the_engine_is_started_with_it():
    assert app_paths.parse_options([]).ask_before_downloads is False
    assert app_paths.parse_options(["--ask-before-downloads"]).ask_before_downloads is True
    assert downloads.asking is False
    downloads.require(lambda: pytest.fail("looked"))   # and then costs nothing


def test_a_step_that_needs_a_download_fails_with_it_and_goes_on_after_it(studio, asking, monkeypatch):
    everything_but(monkeypatch, "whisper-medium", "words-pl")

    async def transcribed(session, source, settings):
        return "La la la"
    monkeypatch.setattr(studio.queue, "lyrics_from", transcribed)
    asyncio.run(first_run(studio))
    studio.sessions["song"]["language"] = "pl"

    assert asyncio.run(retry(studio, "lyrics", {"lyrics": {"source": "whisper"}})) == []
    row = studio.row()
    assert row["state"] == "failed" and ids(row["downloads"]) == ["whisper-medium", "words-pl"]
    assert "1.5 GB" in row["error"]
    step = row["steps"]["lyrics"]
    assert step["state"] == "failed" and ids(step["downloads"]) == ["whisper-medium", "words-pl"]
    assert step["downloads"][1]["bytes"] == 1_262_097_815 and step["downloads"][1]["licence"] == "Apache-2.0"

    everything_but(monkeypatch)   # it was downloaded
    ran = asyncio.run(retry(studio))   # no step named: where it failed
    row = studio.row()
    assert row["state"] == "ready" and "downloads" not in row and ran == ["align ctc", "notes", "write"]


def test_word_times_are_optional(studio, asking, monkeypatch):
    """Lyrics from Whisper need a word model only for the times of the words, which the default alignment doesn't use."""
    everything_but(monkeypatch, "words-pl")
    heard = []

    async def transcribed(session, source, settings):
        heard.append(settings)
        return "La la la"
    monkeypatch.setattr(studio.queue, "lyrics_from", transcribed)
    asyncio.run(first_run(studio))
    studio.sessions["song"]["language"] = "pl"
    asyncio.run(retry(studio, "lyrics", {"lyrics": {"source": "whisper", "word_times": False}}))
    assert studio.row()["state"] == "ready" and heard[0]["word_times"] is False


def test_the_first_run_asks_for_what_the_setup_would_have_brought(studio, asking, monkeypatch):
    everything_but(monkeypatch, "demucs")
    assert asyncio.run(first_run(studio)) == []
    assert ids(studio.row()["downloads"]) == ["demucs"]
    for missing in ("fcpe", "aligner", "game"):
        everything_but(monkeypatch, missing)
        asyncio.run(retry(studio))
        assert ids(studio.row()["downloads"]) == [missing], missing


def test_a_reused_step_needs_nothing(studio, asking, monkeypatch):
    everything_but(monkeypatch)
    asyncio.run(first_run(studio))
    everything_but(monkeypatch, "demucs", "fcpe", "aligner")
    asyncio.run(retry(studio, "notes", {}))
    assert studio.row()["state"] == "ready"


def test_without_it_nothing_is_checked(studio, empty):
    assert asyncio.run(first_run(studio)) == FIRST_RUN and studio.row()["state"] == "ready"


def test_the_models_are_not_fetched_behind_its_back(asking):
    from services import forced_alignment, pitch_detection, syllable_alignment
    for load in (forced_alignment._sung_session, pitch_detection._fcpe_session):
        with pytest.raises(DownloadNeeded):
            load()


def test_no_worse_engine_steps_in_for_a_missing_download(asking, monkeypatch):
    from services import forced_alignment, pitch_detection, syllable_alignment

    def needed(*args, **kwargs):
        raise DownloadNeeded([downloads.word_model("pl")])
    monkeypatch.setattr(pitch_detection, "detect_pitches_fcpe", needed)
    monkeypatch.setattr(forced_alignment, "align_lyrics", needed)
    with pytest.raises(DownloadNeeded):
        pitch_detection.detect_pitches("x.wav")
    with pytest.raises(DownloadNeeded):
        syllable_alignment.align_syllables("x.wav", "la", engine="ctc")
    with pytest.raises(DownloadNeeded):
        syllable_alignment.align_syllables("x.wav", "la", engine="legacy", get_whisper=needed)


def whisperx_stub(monkeypatch, loaded):
    stub = types.ModuleType("whisperx")

    class Model:
        def transcribe(self, audio, **options):
            return {"segments": [{"text": "La la", "start": 0.0, "end": 1.0}], "language": options.get("language") or "pl"}
    stub.load_audio = lambda path: [0.0]
    stub.load_model = lambda name, device, **options: loaded.append((name, options)) or Model()
    stub.load_align_model = lambda language_code, device, **options: loaded.append((language_code, options)) or (None, None)
    stub.align = lambda *a, **k: {"word_segments": [{"word": "La", "start": 0.0, "end": 0.5, "score": 1.0}], "segments": []}
    monkeypatch.setitem(sys.modules, "whisperx", stub)
    monkeypatch.setitem(sys.modules, "whisper", None)   # importing it fails
    monkeypatch.setattr(app, "_whisperx_model_cache", {})


async def transcribe(sid, language, **more):
    answer = await app.transcribe_stream(sid, language, **more)
    events = [json.loads(chunk.removeprefix("data: ")) async for chunk in answer.body_iterator]
    return events[-1]


@pytest.fixture
def song(studio, monkeypatch):   # noqa: F811
    async def no_wait(seconds):
        await real_sleep(0.01)
    real_sleep = asyncio.sleep
    monkeypatch.setattr(asyncio, "sleep", no_wait)
    vocals = studio.folder / "v.wav"
    vocals.write_bytes(b"x")
    studio.sessions["s"] = {"id": "s", "vocal_audio": str(vocals), "artist": "A", "title": "T"}
    return studio.sessions["s"]


def test_a_transcription_says_what_it_needs(song, asking, monkeypatch):
    loaded = []
    whisperx_stub(monkeypatch, loaded)
    everything_but(monkeypatch, "words-pl")
    event = asyncio.run(transcribe("s", "pl"))
    assert event["phase"] == "error" and ids(event["downloads"]) == ["words-pl"] and loaded == []
    event = asyncio.run(transcribe("s", "pl", word_times=False))
    assert event["phase"] == "done" and event["text"] == "La la" and song["whisper_words"] == []
    assert loaded == [("medium", {"compute_type": "int8", "local_files_only": True})]


def test_a_transcription_takes_what_is_here_and_looks_for_nothing_newer(song, asking, monkeypatch):
    loaded = []
    whisperx_stub(monkeypatch, loaded)
    everything_but(monkeypatch)
    assert asyncio.run(transcribe("s", "pl"))["phase"] == "done"
    assert loaded == [("medium", {"compute_type": "int8", "local_files_only": True}), ("pl", {"model_cache_only": True})]


def test_a_transcription_without_it_is_as_before(song, empty, monkeypatch):
    loaded = []
    whisperx_stub(monkeypatch, loaded)
    assert asyncio.run(transcribe("s", "pl"))["phase"] == "done"
    assert loaded == [("medium", {"compute_type": "int8"}), ("pl", {})] and song["whisper_words"]


def test_the_other_transcriptions_ask_too(song, asking, monkeypatch):
    whisperx_stub(monkeypatch, [])
    everything_but(monkeypatch, "whisper-medium")
    for transcription in (lambda: app.transcribe_audio("s", "pl", "balanced"), lambda: app._transcribe_preview_clip("v.wav"),
                          lambda: app._transcribe_clip_for_alignment("v.wav")):
        with pytest.raises(DownloadNeeded):
            transcription()


def test_youtube_asks_for_its_tools(asking):
    with pytest.raises(DownloadNeeded) as needed:
        app._youtube().inspect("dQw4w9WgXcQ")
    assert ids(needed.value.downloads) == ["yt-dlp", "quickjs"]


def test_separations_ask(song, asking, monkeypatch):
    from services import vocal_separation
    monkeypatch.setattr(vocal_separation, "DEMUCS_AVAILABLE", True)
    song["original_audio"] = song["vocal_audio"]

    async def last_event(engine):
        answer = await app.extract_vocals_stream("s", engine)
        return [json.loads(chunk.removeprefix("data: ")) async for chunk in answer.body_iterator][-1]
    for engine in ("demucs", "roformer"):
        event = asyncio.run(last_event(engine))
        assert event["phase"] == "error" and ids(event["downloads"]) == [engine]


def test_a_request_that_needs_a_download_answers_409_with_it():
    from utils.error_handler import service_exception_handler
    answer = asyncio.run(service_exception_handler(None, DownloadNeeded([downloads.word_model("no")])))
    body = json.loads(answer.body)
    assert answer.status_code == 409 and ids(body["downloads"]) == ["words-no"] and "3.9 GB" in body["detail"]


# ── downloading one thing ──
def fetch(id, origin="tauri://localhost"):
    async def events():
        from starlette.requests import Request
        asked = Request({"type": "http", "method": "GET", "path": "/", "query_string": b"", "headers": [(b"origin", origin.encode())]})
        answer = await app.download_one(id, asked)
        return [json.loads(chunk.removeprefix("data: ")) async for chunk in answer.body_iterator]
    return asyncio.run(events())


def test_exactly_the_item_is_downloaded_with_progress(asking, monkeypatch):
    monkeypatch.setattr(downloads, "POLL_SEC", 0.01)
    content = b"x" * 3_000_000
    asked = []

    def opened(url, timeout):
        import io
        asked.append(url)
        answer = io.BytesIO(content)
        answer.headers = {"Content-Length": str(len(content))}
        return answer
    monkeypatch.setattr(downloads.urllib.request, "urlopen", opened)
    events = fetch("words-de")
    assert asked == ["https://download.pytorch.org/torchaudio/models/wav2vec2_voxpopuli_base_10k_asr_de.pt"]
    assert events[-1]["phase"] == "done" and events[-1]["download"]["installed"]
    assert all(event["phase"] == "download" and 0 <= event["percent"] < 100 for event in events[:-1])
    assert (asking / "torch/hub/checkpoints/wav2vec2_voxpopuli_base_10k_asr_de.pt").read_bytes() == content
    assert fetch("words-de")[-1]["phase"] == "done" and len(asked) == 1   # it is here


def test_a_broken_or_damaged_download_leaves_nothing_behind(asking, monkeypatch):
    import io
    monkeypatch.setattr(downloads, "POLL_SEC", 0.01)

    def opened(url, timeout):
        answer = io.BytesIO(b"half")
        answer.headers = {"Content-Length": "8"} if "pytorch.org" in url else {}
        return answer
    monkeypatch.setattr(downloads.urllib.request, "urlopen", opened)
    for id in ("words-de", "demucs"):   # cut off; a checksum that is wrong
        assert fetch(id)[-1]["phase"] == "error"
    assert [p for p in (asking / "torch").rglob("*") if p.is_file()] == []


def test_what_is_not_on_the_list_is_not_downloaded(asking):
    for id in ("words-xx", "../../etc/passwd"):
        with pytest.raises(HTTPException) as refused:
            fetch(id)
        assert refused.value.status_code == 404


def test_another_page_can_not_start_a_download(asking):
    with pytest.raises(HTTPException) as refused:
        fetch("words-de", "https://example.com")
    assert refused.value.status_code == 403


def test_a_word_model_from_hugging_face_is_taken_without_its_language_model(asking, monkeypatch):
    wanted = {}
    stub = types.SimpleNamespace(snapshot_download=lambda repo, **options: wanted.update(repo=repo, **options))
    monkeypatch.setitem(sys.modules, "huggingface_hub", stub)
    downloads._fetch_word_model("pl")
    assert wanted["repo"] == "jonatasgrosman/wav2vec2-large-xlsr-53-polish"
    assert "pytorch_model.bin" in wanted["allow_patterns"] and "language_model/*" in wanted["ignore_patterns"]
    downloads._fetch_word_model("no")
    assert "model.safetensors" in wanted["allow_patterns"] and "pytorch_model.bin" not in wanted["allow_patterns"]


def test_every_entry_of_the_list_can_be_downloaded(asking):
    for entry in downloads.everything(app.MODELS_DIR, app.TOOLS_DIR):
        assert callable(downloads._how(entry["id"], app.MODELS_DIR, app.TOOLS_DIR))


def test_health_says_whether_it_asks(asking):
    assert asyncio.run(app.health_check())["asks_before_downloads"] is True


def test_the_sentence_data_is_put_where_nltk_looks(tmp_path, monkeypatch):
    """NLTK's own downloader refuses to work behind a proxy."""
    import io
    import zipfile
    nltk = pytest.importorskip("nltk")
    monkeypatch.setattr(nltk.data, "path", [str(tmp_path)])
    archive = io.BytesIO()
    with zipfile.ZipFile(archive, "w") as z:
        z.writestr("punkt_tab/english/sent_starters.txt", "the")
    answer = io.BytesIO(archive.getvalue())
    answer.headers = {"Content-Length": str(len(archive.getvalue()))}
    asked, seen = [], []
    monkeypatch.setattr(downloads.urllib.request, "urlopen", lambda url, timeout: asked.append(url) or answer)
    assert not downloads.sentence_data()["installed"]
    downloads._fetch_sentence_data(lambda done, total: seen.append((done, total)))
    assert asked == [downloads.sentence_data()["source"]] and seen[-1][0] == seen[-1][1]
    assert downloads.sentence_data()["installed"]
