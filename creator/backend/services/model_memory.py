"""The models the engine keeps loaded between songs, and how their memory is given back without a restart.

A model is loaded on first use and stays: the next song starts without loading it again. All of them together are most of
what an idle engine holds. `release` drops them and returns the freed memory to the system; the next song loads what it
needs. It is asked for by the app (`POST /api/memory/release`), or done after idle minutes (`--unload-idle-minutes`, off
by default). A step that runs meanwhile keeps the model it has in hand, so a release never breaks one.
"""

import asyncio
import ctypes
import gc
import sys
import threading
import time
from typing import Callable, List, Optional

from utils.logger import log_step

_clock = time.monotonic
_kept: List["Models"] = []
_released = 0.0
wanted = False   # asked for while the queue was working: due when it stops


class Models(dict):
    """The loaded models of one kind, by name or path."""

    def __init__(self, kind: str):
        super().__init__()
        self.kind = kind
        self.used = 0.0
        _kept.append(self)

    def __getitem__(self, name):
        self.used = _clock()
        return super().__getitem__(name)

    def load(self, name, load: Callable):
        """The model `name`, from `load()` the first time."""
        self.used = _clock()
        model = self.get(name)
        if model is None:
            model = self[name] = load()
        return model


def apart(load: Callable):
    """`load()` in a thread of its own. A library may keep an error from its first import (pyannote does, for a missing
    FFmpeg), and with it every function that was running then and all they held: called directly, the caller's model too,
    which then could never be given back."""
    done = {}

    def run():
        try:
            done["model"] = load()
        except BaseException as error:
            done["error"] = error

    thread = threading.Thread(target=run, name="load-model")
    thread.start()
    thread.join()
    if "error" in done:
        raise done["error"]
    return done.pop("model")   # taken out: what is kept of `run` would hold it again


def loaded() -> List[str]:
    return [models.kind for models in _kept if models]


def resident_mb() -> Optional[int]:
    """What this process holds in memory. None where it can't be read without another package."""
    try:
        with open("/proc/self/status", encoding="ascii") as f:
            return next(int(line.split()[1]) for line in f if line.startswith("VmRSS")) // 1024
    except (OSError, StopIteration, ValueError):
        return None


def _give_back() -> None:
    gc.collect()
    if sys.platform == "linux":   # glibc keeps freed memory for itself otherwise
        try:
            ctypes.CDLL(None).malloc_trim(0)
        except (OSError, AttributeError):
            pass


def release() -> dict:
    """Drop every loaded model: {"released": [{"model", "mb"}], "resident_mb": {"before", "after"}}."""
    global _released, wanted
    wanted = False
    before = now = resident_mb()
    _give_back()   # what the last song left behind, so it isn't counted as a model's
    released = []
    now = resident_mb()
    for models in _kept:
        if models:
            models.clear()
            _give_back()
            after = resident_mb()
            released.append({"model": models.kind, "mb": None if after is None else now - after})
            now = after
    _released = _clock()
    log_step("MEMORY", f"Released {', '.join(entry['model'] for entry in released) or 'no models'}: {before} → {now} MB")
    return {"released": released, "resident_mb": {"before": before, "after": now}}


def idle(seconds: float) -> bool:
    """Whether models were used since the last release, but not for `seconds`."""
    used = max((models.used for models in _kept), default=0.0)
    return used > _released and _clock() - used >= seconds


async def watch(seconds: float, working: Callable[[], bool], every: float = 30) -> None:
    """Release after `seconds` without use, for as long as the engine runs."""
    while True:
        await asyncio.sleep(every)
        if not working() and idle(seconds):
            await asyncio.to_thread(release)
