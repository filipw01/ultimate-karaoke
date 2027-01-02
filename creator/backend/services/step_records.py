"""What each processing step of a song ran with and left behind, so a later run can take up its output.

The records are in the session under "steps", one per step (services/pipeline_steps.py):

    {"step", "state": "running" | "done" | "failed" | "skipped", "settings", "fingerprint", "output", "output_hash",
     "started", "finished", "error", "log", "reused"}

`fingerprint` stands for the settings and inputs the step ran with. A finished step whose fingerprint is still the same
is reused. Small outputs are in the record; large ones are files in `sessions/<id>/steps/`. The stems and the lyrics
stay where they always were, in the session's own fields.
"""

import contextlib
import hashlib
import json
import logging
import os
import tempfile
import time
import uuid
from collections import deque
from typing import Callable, Optional

import numpy as np

from services.pipeline_steps import STEPS, effective_settings
from utils.logger import log, log_step

LOG_LINES = 40                  # of a failed step, for the user to read
PITCH_FILE = "pitch.npz"


def plain(value):
    """`value` as JSON stores it: numpy scalars and arrays as numbers and lists, tuples as lists. Refuses the rest,
    because a value written as its `str()` would come back as something else."""
    if isinstance(value, dict):
        return {str(k): plain(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    if isinstance(value, np.ndarray):
        return plain(value.tolist())
    if isinstance(value, np.generic):
        return value.item()
    if value is None or isinstance(value, (str, int, float, bool)):
        return value
    raise TypeError(f"Not a plain value: {type(value).__name__}")


def digest(value) -> str:
    """A short hash of a plain value or of bytes."""
    data = value if isinstance(value, bytes) else json.dumps(plain(value), sort_keys=True, ensure_ascii=False).encode()
    return hashlib.sha256(data).hexdigest()[:16]


def file_stamp(path: Optional[str]) -> Optional[list]:
    """Size and modification time of a file; renaming the song's audio files doesn't change it."""
    try:
        info = os.stat(path)
    except (OSError, TypeError):
        return None
    return [info.st_size, info.st_mtime_ns]


def _write(path: str, save: Callable) -> None:
    """Write a file so that a shutdown leaves either the old one or the new one."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    handle, pending = tempfile.mkstemp(dir=os.path.dirname(path))
    try:
        with os.fdopen(handle, "wb") as f:
            save(f)
        os.replace(pending, path)
    except BaseException:
        os.unlink(pending)
        raise


class _LastLines(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = deque(maxlen=LOG_LINES)

    def emit(self, record):
        self.lines.append(record.getMessage())


class StepRecords:
    """One song's records. `folder` is where its large outputs go, `save` persists the session, `rerun` (the queue's
    list, changed in place) names steps that must run even if their output could be reused."""

    def __init__(self, session: dict, folder: Optional[str], save: Callable[[], None], rerun: Optional[list] = None,
                 before: Optional[Callable[[dict, str, dict], None]] = None):
        self.before = before   # (session, step, settings): called first in a step that runs; may refuse it by raising
        self.session = session
        self.folder = folder
        self.save = save
        self.rerun = rerun if rerun is not None else []

    @property
    def records(self) -> dict:
        return self.session.setdefault("steps", {})

    def output_hash(self, step: str) -> Optional[str]:
        return self.records.get(step, {}).get("output_hash")

    @contextlib.contextmanager
    def step(self, step: str, settings: dict, inputs: dict):
        """Record a step while it runs; the block may fill in `output` and `output_hash`."""
        record = {"step": step, "state": "running", "settings": settings, "fingerprint": fingerprint(step, settings, inputs),
                  "started": time.time(), "finished": None, "output": None, "error": None, "reused": False,
                  "output_hash": self.output_hash(step)}   # of the output that stays until this run has a new one
        self.records[step] = record
        self.save()
        lines = _LastLines()
        log.addHandler(lines)
        try:
            if self.before:
                self.before(self.session, step, settings)
            yield record
        except BaseException as error:
            record.update(state="failed", finished=time.time(), log=list(lines.lines),
                          error=str(getattr(error, "detail", "") or error or type(error).__name__))
            if getattr(error, "downloads", None):   # what to download before it can go on (services/downloads.py)
                record["downloads"] = error.downloads
            self.save()
            raise
        finally:
            log.removeHandler(lines)
        record.update(state="done", finished=time.time())
        if step in self.rerun:
            self.rerun.remove(step)
        self.save()

    def run(self, step: str, settings: dict, inputs: dict, work: Callable, *, reuse: bool):
        """The step's output: the kept one if `reuse` and nothing it depends on has changed, else from `work()`."""
        if reuse and step not in self.rerun:
            kept = self._kept(step, fingerprint(step, settings, inputs))
            if kept is not None:
                self.records[step]["reused"] = True
                log_step("GENERATE", f"Step {step}: reused")
                return kept
        with self.step(step, settings, inputs) as record:
            output = work()
            try:
                record["output"], record["output_hash"] = self._keep(step, output)
            except (OSError, TypeError) as error:   # the chart matters more than being able to reuse this step
                log_step("GENERATE", f"Step {step}: its output couldn't be kept ({error})")
                record["output_hash"] = uuid.uuid4().hex
        return output

    def skip(self, *steps: str) -> None:
        """Nothing is left to do for these: the chart came from USDB. A retry that needs one of them runs it."""
        for step in steps:
            self.records[step] = {"step": step, "state": "skipped", "settings": {}, "fingerprint": None, "output": None,
                                  "output_hash": None, "started": None, "finished": None, "error": None, "reused": False}
            if step in self.rerun:
                self.rerun.remove(step)

    # ── outputs ──
    def _path(self, name: str) -> str:
        return os.path.join(self.folder, name)

    def _keep(self, step: str, output: dict) -> tuple:
        if step == "pitch":
            arrays = {k: v for k, v in output.items() if isinstance(v, np.ndarray)}
            _write(self._path(PITCH_FILE), lambda f: np.savez(f, **arrays))
            rest = plain({k: v for k, v in output.items() if k not in arrays})
            values = b"".join(np.ascontiguousarray(arrays[k]).tobytes() for k in sorted(arrays))
            return {"file": PITCH_FILE, "values": rest, "order": list(output)}, digest(values)
        data = json.dumps(plain(output), ensure_ascii=False).encode()
        if "timings" in output:
            name = f"{step}.json"
            _write(self._path(name), lambda f: f.write(data))
            return {"file": name}, digest(data)
        return plain(output), digest(data)

    def _kept(self, step: str, wanted: str):
        record = self.records.get(step) or {}
        if record.get("state") != "done" or record.get("fingerprint") != wanted or not record.get("output"):
            return None
        kept = record["output"]
        try:
            if step == "pitch":
                with np.load(self._path(kept["file"])) as arrays:
                    return {k: arrays[k] if k in arrays.files else kept["values"][k] for k in kept["order"]}
            if "file" in kept:
                with open(self._path(kept["file"]), encoding="utf-8") as f:
                    return json.load(f)
            return dict(kept)
        except (OSError, ValueError, KeyError) as error:   # removed or damaged: run the step again
            log_step("GENERATE", f"Step {step}: the kept output can't be read ({error})")
            return None


def fingerprint(step: str, settings: dict, inputs: dict) -> str:
    return digest({"step": step, "settings": settings, "inputs": inputs})


def has_output(session: dict, step: str) -> bool:
    """Whether the song has something of this step that a retry could reuse (if its inputs haven't changed)."""
    if step == "download":
        return bool(session.get("original_audio") or session.get("vocal_audio"))
    if step == "separate":
        return bool(session.get("vocal_audio"))
    if step == "lyrics":
        return bool(session.get("lyrics"))
    return ((session.get("steps") or {}).get(step) or {}).get("state") == "done"


def is_open(session: dict, step: str) -> bool:
    """Whether the step still has to run: asked for by a retry and not done yet, or without an output. Audio or lyrics the
    user added after the step failed settle it."""
    asked = step in ((session.get("processing_queue") or {}).get("rerun") or [])
    if step == "lyrics" and lyrics_are_the_users(session):
        return False
    skipped = ((session.get("steps") or {}).get(step) or {}).get("state") == "skipped"
    return asked or not (skipped or has_output(session, step))


def settle(session: dict, *steps: str) -> None:
    """The user uploaded what these steps would have made: an earlier retry of them that failed no longer waits to run
    again. Asking for such a step by name still runs it."""
    rerun = (session.get("processing_queue") or {}).get("rerun") or []
    for step in steps:
        record = (session.get("steps") or {}).get(step) or {}
        if record.get("state") == "running":
            continue
        if step in rerun:
            rerun.remove(step)
        if record.get("state") == "failed":
            del session["steps"][step]


def lyrics_are_the_users(session: dict) -> bool:
    """Whether the lyrics were typed or edited by the user, not left by the queue's lyrics step."""
    if not session.get("lyrics"):
        return False
    known = ((session.get("steps") or {}).get("lyrics") or {}).get("output_hash")
    to_replace = (session.get("processing_queue") or {}).get("lyrics_before")   # a retry was asked to replace these
    return digest(session["lyrics"]) not in (known, to_replace)


def lyrics_match(session: dict) -> Optional[dict]:
    """Which song LRCLIB's lyrics are of, next to the one asked for (lyrics_search.match_of). None when the song has other
    lyrics, or they were found before this was kept."""
    record = (session.get("steps") or {}).get("lyrics") or {}
    if record.get("state") != "done" or not session.get("lyrics") or lyrics_are_the_users(session):
        return None
    return record.get("match")


def summary(session: dict) -> list:
    """All steps for the queue's list: {"step", "state", "settings", "seconds", "reused", "error", "log"?, "downloads"?,
    "quality"?, "usdb"?}. State: "done",
    "running", "failed", "skipped" (USDB's chart made it unnecessary), or "waiting" (not run yet, or to run again)."""
    records = session.get("steps") or {}
    rows = []
    for step in STEPS:
        record = records.get(step) or {}
        state = record.get("state") or "waiting"
        if not is_open(session, step):
            state = "skipped" if state == "skipped" else "done"
        elif state in ("done", "skipped"):
            state = "waiting"
        settings = dict(effective_settings(step, session.get("step_settings")) if state == "waiting" or not record
                        else record["settings"])
        settings.pop("text", None)   # pasted lyrics: too long for a list that is asked for every two seconds
        row = {"step": step, "state": state, "settings": settings, "reused": bool(record.get("reused")) and state == "done",
               "seconds": round(record["finished"] - record["started"], 1) if record.get("finished") else None,
               "error": record.get("error") if state == "failed" else None}
        if state == "failed" and record.get("log"):
            row["log"] = record["log"]
        if state == "failed" and record.get("downloads"):
            row["downloads"] = record["downloads"]
        if state == "done" and record.get("quality"):   # of a written chart (services/quality_notes.py)
            row["quality"] = record["quality"]
        if state == "done" and record.get("usdb"):   # of the lyrics step: {"id", "shift_ms"}
            row["usdb"] = record["usdb"]
        rows.append(row)
    return rows
