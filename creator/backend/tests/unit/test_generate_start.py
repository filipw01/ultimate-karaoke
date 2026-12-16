"""Generation in the background: whoever polls learns how it ended."""

import asyncio
import threading

import pytest


@pytest.fixture
def start(monkeypatch, tmp_path):
    import main
    sessions = {}
    monkeypatch.setattr(main, "sessions", sessions)
    monkeypatch.setattr(main, "SESSIONS_DIR", str(tmp_path))

    def run(session, **more):
        sessions["song"] = {"id": "song", "status": "uploaded", **session}
        before = set(threading.enumerate())
        asyncio.run(main.generate_start("song", **more))
        for thread in set(threading.enumerate()) - before:
            thread.join(10)
        return asyncio.run(main.get_generation_result("song"))
    return run


def test_an_error_before_the_first_step_is_reported(start):
    answer = start({"vocal_audio": None, "lyrics": "la"})
    assert answer == {"status": "error", "current_status": "generation_failed", "message": "Upload or extract vocals first"}


def test_an_old_error_is_not_reported_again(start):
    answer = start({"vocal_audio": None, "lyrics": "la", "status": "generation_failed", "error": "something else"})
    assert answer["message"] == "Upload or extract vocals first"


def test_a_failed_step_keeps_its_own_message(start, monkeypatch, tmp_path):
    from services import generation_steps
    def fail(*_):
        raise ValueError("No tempo was found in this audio.")
    monkeypatch.setattr(generation_steps, "tempo", fail)
    vocals = tmp_path / "v.wav"
    vocals.write_bytes(b"v")
    answer = start({"vocal_audio": str(vocals), "lyrics": "la"})
    assert answer["status"] == "error" and answer["message"] == "No tempo was found in this audio."
