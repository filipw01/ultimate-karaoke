"""Run songs through the queue's default path and record, or replay, what the models return.

The charts of two runs differ because of the models (Demucs shifts its input by a random time, GAME draws random
numbers), so a code change can't be judged by running the song twice. A **recording** keeps every model's answer
next to the chart it led to; a **replay** runs today's code on those answers. Then the chart, the timings and the
summary must be byte-identical, and anything that differs is the code's doing.

What counts as a model (everything else really runs): vocal separation, LRCLIB's answers, the aligner's emissions,
the pitch tracks (FCPE, PYIN), GAME's notes per line, Whisper. Each is replaced at its function in `services/`,
looked up when it is called, so code around it can move freely.
"""

import asyncio
import contextlib
import hashlib
import json
import os
import shutil
import tempfile
import time
from pathlib import Path
from typing import Callable, Iterable, List, Optional

import numpy as np

from services.step_records import plain

# What differs between two identical runs: random file names and the clock.
VOLATILE_RESULT_KEYS = {"txt_file", "midi_file", "summary_file", "elapsed_seconds"}
OUTPUTS = {"txt_file": "chart.txt", "midi_file": "pitches.mid", "summary_file": "summary.txt"}


class ReplayMismatch(RuntimeError):
    """The code asked a model something the recording has no answer for."""


# ── fingerprints of model inputs ────────────────────────────
def file_hash(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 22), b""):
            digest.update(block)
    return digest.hexdigest()


def array_hash(*arrays) -> str:
    digest = hashlib.sha256()
    for array in arrays:
        array = np.ascontiguousarray(array)
        digest.update(f"{array.dtype}{array.shape}".encode())
        digest.update(array.tobytes())
    return digest.hexdigest()


# ── the models' answers on disk ─────────────────────────────
class Tape:
    """The answers of one song's models, in `folder`: calls.json plus one file per large answer.

    Calls are kept per model in order; a replayed call must come with the recorded input. Problems are collected as
    well as raised, because the pipeline catches a failing model and goes on without it.
    """

    def __init__(self, folder: str, recording: bool):
        self.folder = Path(folder)
        self.recording = recording
        self.problems: List[str] = []
        self.position: dict = {}
        if recording:
            self.folder.mkdir(parents=True, exist_ok=True)
            self.calls: dict = {}
        else:
            self.calls = json.loads((self.folder / "calls.json").read_text(encoding="utf-8"))

    def add(self, model: str, key: dict, answer) -> None:
        self.calls.setdefault(model, []).append({"input": plain(key), "answer": answer})

    def next(self, model: str, key: dict):
        index = self.position.get(model, 0)
        self.position[model] = index + 1
        recorded = self.calls.get(model, [])
        if index >= len(recorded):
            self._fail(f"{model}: call {index + 1}, the recording has {len(recorded)}")
        wanted, got = recorded[index]["input"], plain(key)
        changed = [k for k in {*wanted, *got} if wanted.get(k) != got.get(k)]
        if changed:
            self._fail(f"{model}: call {index + 1} has another input ({', '.join(sorted(changed))})")
        return recorded[index]["answer"]

    def _fail(self, message: str):
        self.problems.append(message)
        raise ReplayMismatch(message)

    def finish(self) -> List[str]:
        """Write the recording, or list what a replay did differently (calls it never made included)."""
        if self.recording:
            (self.folder / "calls.json").write_text(json.dumps(self.calls, ensure_ascii=False), encoding="utf-8")
            return []
        unused = [f"{model}: {self.position.get(model, 0)} of {len(calls)} recorded calls made"
                  for model, calls in self.calls.items() if self.position.get(model, 0) < len(calls)]
        return list(self.problems or unused)

    def rewind(self) -> None:
        """Give the same answers once more."""
        self.position.clear()
        self.problems.clear()

    def path(self, name: str) -> str:
        return str(self.folder / name)

    def new_file(self, stem: str, suffix: str) -> str:
        number = 1
        while (self.folder / f"{stem}_{number}{suffix}").exists():
            number += 1
        return f"{stem}_{number}{suffix}"


def _taped(tape: Tape, model: str, real: Callable, key: Callable, save: Callable, load: Callable) -> Callable:
    """`real` with its answers recorded, or the recorded answers in its place."""
    def call(*args, **kwargs):
        if not tape.recording:
            return load(tape.next(model, key(*args, **kwargs)), *args, **kwargs)
        question = key(*args, **kwargs)
        try:
            answer = real(*args, **kwargs)
        except Exception as error:   # a failing model is an answer too: the pipeline falls back
            tape.add(model, question, {"error": f"{type(error).__name__}: {error}"})
            raise
        tape.add(model, question, save(answer))
        return answer
    return call


def _raise_recorded(answer) -> None:
    if isinstance(answer, dict) and "error" in answer:
        raise RuntimeError(answer["error"])


@contextlib.contextmanager
def taped_models(tape: Tape):
    """The models in `services/` recorded to, or played from, `tape`."""
    from services import (forced_alignment, game_notes, lyrics_search, pitch_detection, roformer_separation,
                          vocal_separation)

    def save_stems(answer):
        stems = []
        for kind, path in zip(("vocals", "instrumental"), answer):
            name = tape.new_file(kind, os.path.splitext(path)[1]) if path else None
            if path:
                shutil.copy2(path, tape.path(name))
            stems.append({"file": name, "as": os.path.basename(path)} if path else None)
        return {"stems": stems}

    def load_stems(answer, _mix, output_dir, *args, **kwargs):
        _raise_recorded(answer)
        out = []
        for stem in answer["stems"]:
            target = os.path.join(output_dir, stem["as"]) if stem else None
            if stem:
                shutil.copy2(tape.path(stem["file"]), target)
            out.append(target)
        return tuple(out)

    def save_array(answer):
        name = tape.new_file("emissions", ".npy")
        np.save(tape.path(name), answer)
        return {"file": name}

    def save_pitch(answer):
        name = tape.new_file("pitch", ".npz")
        arrays = {k: v for k, v in answer.items() if isinstance(v, np.ndarray)}
        np.savez(tape.path(name), **arrays)
        return {"file": name, "order": list(answer), "plain": plain({k: v for k, v in answer.items() if k not in arrays})}

    def load_pitch(answer, *args, **kwargs):
        _raise_recorded(answer)
        with np.load(tape.path(answer["file"])) as arrays:
            return {k: arrays[k] if k in arrays.files else answer["plain"][k] for k in answer["order"]}

    def load_array(answer, *args, **kwargs):
        _raise_recorded(answer)
        return np.load(tape.path(answer["file"]))

    def load_value(answer, *args, **kwargs):
        _raise_recorded(answer)
        return answer["value"]

    def save_value(answer):
        return {"value": plain(answer)}

    audio_key = lambda path, *args, **kwargs: {"audio": file_hash(path)}
    patches = [
        (vocal_separation, "separate_vocals", "demucs", audio_key, save_stems, load_stems),
        (roformer_separation, "separate_vocals", "roformer", audio_key, save_stems, load_stems),
        (lyrics_search, "fetch", "lrclib", lambda params, *a, **k: {"params": params}, save_value, load_value),
        (forced_alignment, "compute_emissions", "emissions",
         lambda path, device="cpu", cache_dir=None, model_name="sung", on_progress=None:
             {"audio": file_hash(path), "model": model_name}, save_array, load_array),
        (pitch_detection, "detect_pitches_fcpe", "fcpe", audio_key, save_pitch, load_pitch),
        (pitch_detection, "detect_pitches_pyin", "pyin", audio_key, save_pitch, load_pitch),
        (game_notes, "extract", "game",
         lambda folder, waveform, known, language="en":
             {"audio": array_hash(np.asarray(waveform)), "known": list(known), "language": language},
         save_value, lambda answer, *a, **k: [tuple(n) for n in load_value(answer)]),
    ]
    originals = []

    def patch(module, name, value):
        originals.append((module, name, getattr(module, name)))
        setattr(module, name, value)

    try:
        for module, name, model, key, save, load in patches:
            patch(module, name, _taped(tape, model, getattr(module, name), key, save, load))
        if not tape.recording:   # a replay needs no models installed
            patch(game_notes, "is_downloaded", lambda models_dir: bool(tape.calls.get("game")))
            patch(vocal_separation, "DEMUCS_AVAILABLE", True)
        yield tape
    finally:
        for module, name, value in reversed(originals):
            setattr(module, name, value)


# ── a song through the queue ────────────────────────────────
def load_engine(data_dir: str):
    """main.py with its data in `data_dir` (which has to be decided before the import)."""
    from utils import app_paths
    app_paths.DATA_DIR = Path(data_dir)
    import main
    return main


async def queue_song(main, song: dict, audio_path: str) -> dict:
    """What "Add songs" does with one file: upload it with its language, let the queue's worker finish it."""
    from fastapi import UploadFile
    with open(audio_path, "rb") as f:
        uploaded = await main.upload_audio(UploadFile(f, filename=os.path.basename(audio_path)),
                                           queue_language=song["language"])
    # No await since the song was queued, so the worker has not started: what the user confirms or changes now counts.
    session = main.sessions[uploaded["session_id"]]
    session["language2"] = song.get("language2")
    for key in ("artist", "title"):
        if song.get(key):
            session[key] = song[key]
    await main.processing_queue.worker
    return session


def save_outputs(main, session: dict, folder: str, seconds: float) -> None:
    """The song's results as files that can be compared: the written files as they are, the rest as result.json."""
    os.makedirs(folder, exist_ok=True)
    result = session.get("result") or {}
    for key, name in OUTPUTS.items():
        if result.get(key):
            shutil.copy2(os.path.join(main.DOWNLOADS_DIR, result[key]), os.path.join(folder, name))
    queue = session["processing_queue"]
    with open(os.path.join(folder, "result.json"), "w", encoding="utf-8") as f:
        json.dump({
            "state": queue["state"], "error": queue.get("error"), "lyrics": session.get("lyrics"),
            "result": plain({k: v for k, v in result.items() if k not in VOLATILE_RESULT_KEYS | {"pitch_data"}}),
            "pitch_hash": array_hash(*[v for _, v in sorted((result.get("pitch_data") or {}).items())
                                       if isinstance(v, np.ndarray)]),
        }, f, ensure_ascii=False, indent=1)
    with open(os.path.join(folder, "run.json"), "w") as f:   # not compared
        json.dump({"seconds": round(seconds, 1), "generate_seconds": result.get("elapsed_seconds")}, f)


async def retry_song(main, sid: str, step: str) -> dict:
    """What "Retry from this step" does with a finished song after the app was restarted."""
    main.save_session(sid)
    main.sessions.clear()
    main.load_sessions()
    session = main.sessions[sid]
    main.processing_queue.retry(session, step)
    await main.processing_queue.worker
    return session


def run_song(main, song: dict, audio_path: str, out_dir: str, tape_dir: str, recording: bool,
             retries: Iterable[str] = ()) -> List[str]:
    """One song, its outputs in `out_dir`, the models recorded to or played from `tape_dir`. Returns what a replay
    asked the models differently. After a replay the song is retried from each of the steps `retries`, with the outputs
    in `out_dir`/<step>."""
    started = time.time()
    tape = Tape(tape_dir, recording)
    with taped_models(tape):
        session = asyncio.run(queue_song(main, song, audio_path))
        save_outputs(main, session, out_dir, time.time() - started)
        problems = tape.finish()
        for step in retries:
            tape.rewind()
            started = time.time()
            session = asyncio.run(retry_song(main, session["id"], step))
            save_outputs(main, session, os.path.join(out_dir, step), time.time() - started)
            problems += [f"from {step}: {problem}" for problem in tape.problems]
    sid = session["id"]
    main.sessions.pop(sid)
    for name in session.get("generated_files", []):
        main._safe_unlink_download_name(name)
    shutil.rmtree(os.path.join(main.UPLOAD_DIR, sid), ignore_errors=True)
    shutil.rmtree(os.path.join(main.SESSIONS_DIR, sid), ignore_errors=True)
    main._safe_unlink(os.path.join(main.SESSIONS_DIR, f"{sid}.json"))
    return problems


def engine_for_runs(models_dir: Optional[str]):
    """The engine on an empty temporary data folder, with GAME, the aligner and FCPE taken from `models_dir`."""
    data = tempfile.mkdtemp(prefix="ultrastar-eval-")
    main = load_engine(data)
    if models_dir:
        main.MODELS_DIR = main.model_store.MODELS_DIR = os.path.expanduser(models_dir)
    return main, data
