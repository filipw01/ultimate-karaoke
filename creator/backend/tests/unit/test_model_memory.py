"""Loaded models are given back: on request, when the queue stops, or after idle minutes."""

import asyncio

import pytest
from fastapi import HTTPException

from services import model_memory
from tests.unit.test_processing_retry import FIRST_RUN, request, studio   # noqa: F401 (studio is a fixture)


@pytest.fixture
def loaded(monkeypatch):
    """Only this test's models, loaded once."""
    monkeypatch.setattr(model_memory, "_kept", [])
    monkeypatch.setattr(model_memory, "_released", 0.0)
    monkeypatch.setattr(model_memory, "wanted", False)
    models = model_memory.Models("Aligner")
    models.load("sung", object)
    return models


def test_a_model_is_loaded_once_and_again_after_a_release(loaded):
    first = loaded.load("sung", lambda: pytest.fail("it is loaded already"))
    assert model_memory.loaded() == ["Aligner"]
    answer = model_memory.release()
    assert [entry["model"] for entry in answer["released"]] == ["Aligner"] and model_memory.loaded() == []
    assert set(answer["resident_mb"]) == {"before", "after"}
    assert loaded.load("sung", object) is not first
    assert model_memory.release()["released"] and model_memory.release()["released"] == []


def test_every_model_the_services_keep_can_be_released():
    import main
    from services import forced_alignment, game_notes, pitch_detection, roformer_separation
    for kept in (forced_alignment._model_cache, game_notes._sessions, pitch_detection._fcpe_cache,
                 roformer_separation._sessions, main._whisperx_model_cache, main._whisper_model_cache):
        assert isinstance(kept, model_memory.Models) and any(kept is one for one in model_memory._kept)


def test_the_app_gives_memory_back_between_songs(studio, loaded):   # noqa: F811
    async def run():
        answer = await studio.main.release_memory(request())
        assert not answer["waiting"] and answer["released"][0]["model"] == "Aligner"
        with pytest.raises(HTTPException) as error:
            await studio.main.release_memory(request(origin=b"https://elsewhere.example"))
        assert error.value.status_code == 403
        assert (await studio.main.get_memory())["loaded"] == []
    asyncio.run(run())


def test_while_a_song_is_processed_it_waits_for_the_queue_to_stop(studio, loaded):   # noqa: F811
    async def run():
        answers = []

        def ask():   # in the thread of a generation step, as a song is about to be sung
            studio.queue.pause()
            answers.append(asyncio.run_coroutine_threadsafe(studio.main.release_memory(request()), loop).result())
        loop = asyncio.get_running_loop()
        studio.queue.on_stop = studio.main._release_if_wanted
        studio.during["pitch"] = ask
        studio.add()
        ran = await studio.finish()
        assert ran == FIRST_RUN[:4]   # paused after the step
        assert answers[0]["waiting"] and answers[0]["released"] == []
        for _ in range(100):
            if not model_memory.loaded():
                break
            await asyncio.sleep(.01)
        assert model_memory.loaded() == []
        loaded.load("sung", object)
        studio.during.clear()
        studio.queue.resume()
        assert await studio.finish() == FIRST_RUN[4:]
        assert model_memory.loaded() == ["Aligner"]   # asked once, released once
    asyncio.run(run())


def test_unloading_after_idle_minutes_is_off_unless_asked_for(loaded, monkeypatch):
    from utils.app_paths import parse_options
    assert parse_options([]).unload_idle_minutes == 0
    assert parse_options(["--unload-idle-minutes", "10"]).unload_idle_minutes == 10
    now = [1000.0]
    monkeypatch.setattr(model_memory, "_clock", lambda: now[0])
    loaded.load("sung", object)
    now[0] += 9 * 60
    assert not model_memory.idle(10 * 60)
    now[0] += 61
    assert model_memory.idle(10 * 60)
    model_memory.release()
    assert not model_memory.idle(10 * 60)   # nothing has been used since


def test_the_idle_watch_leaves_a_working_queue_alone(loaded, monkeypatch):
    working = [True, True, False]
    monkeypatch.setattr(model_memory, "idle", lambda seconds: True)

    async def run():
        task = asyncio.create_task(model_memory.watch(60, lambda: working.pop(0) if working else False, every=.001))
        await asyncio.sleep(.0005)
        assert model_memory.loaded() == ["Aligner"]
        for _ in range(200):
            if not model_memory.loaded():
                break
            await asyncio.sleep(.005)
        task.cancel()
        assert model_memory.loaded() == [] and not working
    asyncio.run(run())


def test_an_error_a_library_keeps_from_loading_does_not_hold_the_model():
    """WhisperX's packages keep an error from their first import, and with it every frame that was running."""
    import gc
    import weakref
    kept = []

    class Model:
        pass

    def load():
        try:
            raise ImportError("an optional part is missing")
        except ImportError as error:
            kept.append(error)
        return Model()

    def song():
        model = model_memory.apart(load)
        return weakref.ref(model)

    model = song()
    gc.collect()
    assert kept and model() is None


def test_an_error_of_loading_apart_reaches_the_caller():
    def load():
        raise OSError("no such model")
    with pytest.raises(OSError, match="no such model"):
        model_memory.apart(load)
