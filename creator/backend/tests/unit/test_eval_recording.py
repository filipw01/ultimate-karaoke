"""Recording and replaying the models' answers, with made-up models and a short made-up song."""

import json
import shutil
import types

import numpy as np
import pytest

from eval import recording
from eval.compare import exact_differences
from eval.recording import ReplayMismatch, Tape, plain, taped_models


def test_plain_keeps_numbers_and_refuses_what_json_would_hide():
    assert plain({"a": np.float64(1.5), "b": np.arange(2), "c": (1, None)}) == {"a": 1.5, "b": [0, 1], "c": [1, None]}
    with pytest.raises(TypeError):
        plain({"a": object()})


def test_tape_gives_the_answers_back_in_order_and_checks_the_input(tmp_path):
    tape = Tape(str(tmp_path), recording=True)
    tape.add("game", {"known": (1, 2)}, "first")
    tape.add("game", {"known": (3,)}, "second")
    assert tape.finish() == []

    replay = Tape(str(tmp_path), recording=False)
    assert replay.next("game", {"known": [1, 2]}) == "first"
    assert replay.finish() == ["game: 1 of 2 recorded calls made"]
    with pytest.raises(ReplayMismatch):
        replay.next("game", {"known": [4]})
    with pytest.raises(ReplayMismatch):
        replay.next("game", {"known": [5]})
    assert replay.finish() == ["game: call 2 has another input (known)", "game: call 3, the recording has 2"]


@pytest.fixture
def fake_models(monkeypatch, tmp_path):
    """Every model of the default path as a cheap function that answers differently each time, as GAME and Demucs do."""
    from services import forced_alignment, game_notes, lyrics_search, pitch_detection, vocal_separation
    calls = {"n": 0}

    def count():
        calls["n"] += 1
        return calls["n"]

    def separate(mix, output_dir, on_progress=None):
        vocals, rest = f"{output_dir}/song_vocals.wav", f"{output_dir}/song_no_vocals.wav"
        shutil.copy2(mix, vocals)
        shutil.copy2(mix, rest)
        return vocals, rest

    def emissions(path, device="cpu", cache_dir=None, model_name="sung", on_progress=None):
        out = np.full((400, forced_alignment.NUM_CLASSES), -8.0, np.float32)
        out[:, forced_alignment.BLANK] = -0.1
        for k, letter in enumerate("lalala"):
            out[50 + 40 * k] = -8.0
            out[50 + 40 * k, forced_alignment.VOCAB[letter]] = -0.01
        return out

    def fcpe(path):
        midi = np.full(800, 57.0 + count())
        return {"times": np.arange(800) * 0.01, "frequencies": 440 * 2 ** ((midi - 69) / 12),
                "confidences": np.ones(800), "midi_notes": midi.astype(int), "sample_rate": 16000, "method": "FCPE"}

    monkeypatch.setattr(vocal_separation, "separate_vocals", separate)
    monkeypatch.setattr(vocal_separation, "DEMUCS_AVAILABLE", True)
    monkeypatch.setattr(lyrics_search, "fetch", lambda params: [
        {"id": count(), "trackName": "Song", "artistName": "Singer", "plainLyrics": "la la\nla", "duration": 8}])
    monkeypatch.setattr(forced_alignment, "compute_emissions", emissions)
    monkeypatch.setattr(pitch_detection, "detect_pitches_fcpe", fcpe)
    monkeypatch.setattr(game_notes, "is_downloaded", lambda folder: True)
    monkeypatch.setattr(game_notes, "extract", lambda folder, wave, known, language="en": [
        (0.0, len(wave) / 44100, True, float(60 + count()))])
    return calls


@pytest.fixture
def engine(monkeypatch, tmp_path):
    import main
    from services.processing_queue import ProcessingQueue
    sessions = {}
    for key in ("UPLOAD_DIR", "SESSIONS_DIR", "DOWNLOADS_DIR"):
        (tmp_path / key).mkdir()
        monkeypatch.setattr(main, key, str(tmp_path / key))
    monkeypatch.setattr(main, "sessions", sessions)
    monkeypatch.setattr(main.processing_queue, "sessions", sessions)
    monkeypatch.setattr(main.processing_queue, "publish", None)
    monkeypatch.setattr(main.processing_queue, "worker", None)
    return main


@pytest.fixture
def song(tmp_path):
    import soundfile
    path = tmp_path / "Singer - Song.wav"
    time = np.arange(8 * 44100) / 44100
    soundfile.write(path, 0.3 * np.sin(2 * np.pi * 220 * time) * (np.sin(2 * np.pi * 2 * time) > 0), 44100)
    return {"name": "Song", "language": "en"}, str(path)


def test_a_replay_gives_the_recorded_chart_byte_for_byte(engine, fake_models, song, tmp_path):
    entry, audio = song
    recorded, replayed = str(tmp_path / "recorded"), str(tmp_path / "replayed")
    tape = str(tmp_path / "recorded" / "models")
    assert recording.run_song(engine, entry, audio, recorded, tape, recording=True) == []
    result = json.loads((tmp_path / "recorded" / "result.json").read_text())
    assert (result["state"], result["error"]) == ("ready", None)
    assert [t["syllable"] for t in result["result"]["syllable_timings"]] == ["la "] * 3
    assert "la" in (tmp_path / "recorded" / "chart.txt").read_text()

    made = fake_models["n"]
    assert recording.run_song(engine, entry, audio, replayed, tape, recording=False) == []
    assert fake_models["n"] == made, "a replay must not run a model"
    assert exact_differences(recorded, replayed) == []
    assert engine.sessions == {} and not list((tmp_path / "UPLOAD_DIR").iterdir())

    # A second live run does differ: that is why the replay exists.
    again = str(tmp_path / "again")
    recording.run_song(engine, entry, audio, again, again + "/models", recording=True)
    assert exact_differences(recorded, again)


def test_a_retry_from_any_step_gives_the_recorded_chart_too(engine, fake_models, song, tmp_path):
    entry, audio = song
    recorded, replayed, tape = (str(tmp_path / name) for name in ("recorded", "replayed", "recorded/models"))
    recording.run_song(engine, entry, audio, recorded, tape, recording=True)
    steps = ("tempo", "pitch", "align", "notes", "write")
    assert recording.run_song(engine, entry, audio, replayed, tape, recording=False, retries=steps) == []
    for step in steps:
        assert exact_differences(recorded, f"{replayed}/{step}") == []
    assert engine.sessions == {}


def test_a_replay_notices_changed_code(engine, fake_models, song, tmp_path, monkeypatch):
    from services import consonant_trim
    entry, audio = song
    recorded, tape = str(tmp_path / "recorded"), str(tmp_path / "recorded" / "models")
    recording.run_song(engine, entry, audio, recorded, tape, recording=True)

    real = consonant_trim.trim
    monkeypatch.setattr(consonant_trim, "trim", lambda timings, *a, **k: [
        {**t, "end": t["end"] + 0.0001} for t in real(timings, *a, **k)])
    replayed = str(tmp_path / "replayed")
    assert recording.run_song(engine, entry, audio, replayed, tape, recording=False) == []
    assert any("syllable_timings[0].end" in d for d in exact_differences(recorded, replayed))


def test_a_replay_notices_a_model_asked_something_else(engine, fake_models, song, tmp_path, monkeypatch):
    from services import game_notes
    entry, audio = song
    tape = str(tmp_path / "recorded" / "models")
    recording.run_song(engine, entry, audio, str(tmp_path / "recorded"), tape, recording=True)
    monkeypatch.setattr(game_notes, "PAD_SEC", 0.1)
    problems = recording.run_song(engine, entry, audio, str(tmp_path / "replayed"), tape, recording=False)
    assert any(p.startswith("game: call 1 has another input (audio") for p in problems)


def test_models_are_put_back_after_a_run(tmp_path):
    from services import game_notes, lyrics_search
    before = game_notes.extract, game_notes.is_downloaded, lyrics_search.fetch
    with taped_models(Tape(str(tmp_path), recording=True)):
        assert lyrics_search.fetch is not before[2]
    assert (game_notes.extract, game_notes.is_downloaded, lyrics_search.fetch) == before
