"""The lyrics aligner and the pitch model as files of the app's own, in its models folder beside GAME.

They are downloaded from who made them, at a pinned revision, and a file counts only with the original's size and SHA-256.
A right copy that is already in the Hugging Face cache, from whichever repository, is taken over without a download: a hard
link to it, or a copy where the two folders are on different drives. From then on the cache isn't needed.

The checksum is read once, when a file comes in. Whether a model is here is decided by its size, without the network.
"""

import glob
import hashlib
import os
import threading
import urllib.request
from contextlib import contextmanager
from typing import Callable, Iterable, Iterator, Optional

from utils.app_paths import user_data_dir
from utils.logger import log_step

# `id`: its entry in services/downloads.py
ALIGNER = {"id": "aligner", "folder": "tunestudio-aligner-4c6edce", "file": "aligner.onnx",
           "repo": "tuneperfect/tunestudio-aligner", "revision": "4c6edce202fae335e6239c09ea17ecddcf29b42e",
           "bytes": 1_262_284_621, "sha256": "597a1d775df8f7fe3c94310568751ef9253645b4d8cdf21bb7a3da1ab80225a1"}
FCPE = {"id": "fcpe", "folder": "fcpe-f99224c", "file": "fcpe.onnx",
        "repo": "tuneperfect/fcpe-onnx", "revision": "f99224c40e48c8c84fa9935ff2cc6c3e92ec6ccf",
        "bytes": 47_805_126, "sha256": "09c5717de92ddd5e4efc5177104f973d205102b2b5596ba91eeb19711cb90d12"}

MODELS_DIR: Optional[str] = None   # another folder than the data folder's (the evaluation)
BLOCK = 1 << 20

_locks: dict = {}       # path of a model → who brings it in
_refused: set = set()   # copies in the cache that turned out not to be the model


class ModelUnavailable(RuntimeError):
    """The model can't be had, for a reason somebody has to know: no other engine takes its place."""


def models_dir() -> str:
    return MODELS_DIR or os.path.join(str(user_data_dir()), "models")


def model_path(model: dict) -> str:
    return os.path.join(models_dir(), model["folder"], model["file"])


def _has_size(path: str, model: dict) -> bool:
    try:
        return os.path.isfile(path) and os.path.getsize(path) == model["bytes"]
    except OSError:
        return False


def own_file(model: dict) -> Optional[str]:
    """The model in the app's own folder, else None."""
    path = model_path(model)
    return path if _has_size(path, model) else None


def cache_repos(model: dict) -> list:
    """The folders in the Hugging Face cache that hold a file like this model."""
    return sorted({repo for repo, _ in _cached(model)})


def _cached(model: dict) -> Iterator[tuple]:
    from services.downloads import _hf_hub
    for repo in sorted(glob.glob(os.path.join(glob.escape(_hf_hub()), "models--*"))):
        inside = glob.escape(repo)
        # The cache names a blob by its SHA-256; without symlinks (Windows) the file is in the snapshot itself
        for path in [os.path.join(repo, "blobs", model["sha256"]),
                     *glob.glob(os.path.join(inside, "snapshots", "*", model["file"])),
                     *glob.glob(os.path.join(inside, "snapshots", "*", "*", model["file"]))]:
            path = os.path.realpath(path)
            if _has_size(path, model) and _mark(path) not in _refused:
                yield repo, path


def _mark(path: str) -> tuple:
    try:
        return path, os.stat(path).st_mtime_ns
    except OSError:
        return path, 0


def find(model: dict) -> Optional[str]:
    """Where the model is: the app's own file, or a copy in the cache that `take_over` can use. Changes nothing."""
    return own_file(model) or next((path for _, path in _cached(model)), None)


def is_here(model: dict) -> bool:
    return find(model) is not None


@contextmanager
def _writing(model: dict):
    try:
        yield
    except OSError as error:
        raise ModelUnavailable(f"The model {model['file']} couldn't be saved in {os.path.dirname(model_path(model))}: "
                               f"{error.strerror or error}") from error


def _remove(path: str) -> None:
    if os.path.lexists(path):
        os.remove(path)


def _blocks(source) -> Iterator[bytes]:
    return iter(lambda: source.read(BLOCK), b"")


def _sha256(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in _blocks(f):
            digest.update(block)
    return digest.hexdigest()


def _write(model: dict, partial: str, blocks: Iterable[bytes], on_progress: Optional[Callable] = None) -> str:
    """The blocks as a new file; returns its SHA-256."""
    digest, done = hashlib.sha256(), 0
    with _writing(model):
        out = open(partial, "xb")   # never into a file that is there: it could be a link to the cache's
    try:
        for block in blocks:
            with _writing(model):
                out.write(block)
            digest.update(block)
            done += len(block)
            if on_progress:
                on_progress(done, model["bytes"])
        with _writing(model):
            out.flush()
            os.fsync(out.fileno())
    finally:
        try:
            out.close()
        except OSError:   # the disk is full, which was said above
            pass
    return digest.hexdigest()


@contextmanager
def _incoming(model: dict):
    """The path to bring the model in at, before it gets its name. Whatever happens, nothing is left there."""
    partial = model_path(model) + ".part"
    with _writing(model):
        os.makedirs(os.path.dirname(partial), exist_ok=True)
        _remove(partial)   # from an engine that was ended in the middle
    try:
        yield partial
    finally:
        try:
            _remove(partial)
        except OSError:
            pass


def _lock(model: dict) -> threading.RLock:
    return _locks.setdefault(model_path(model), threading.RLock())


def take_over(model: dict) -> Optional[str]:
    """The app's own file, made from a copy in the Hugging Face cache when it isn't there yet; None when there is neither.
    No network. Raises ModelUnavailable when the models folder can't be written."""
    with _lock(model):
        if own_file(model):
            return own_file(model)
        for _, copy in _cached(model):
            if _take(model, copy):
                log_step("MODEL_STORE", f"{model['file']}: taken over from {copy}")
                return model_path(model)
    return None


def _take(model: dict, copy: str) -> bool:
    mark = _mark(copy)
    with _incoming(model) as partial:
        try:
            try:
                os.link(copy, partial)
                checksum = _sha256(partial)
            except OSError:   # another drive, or one without hard links
                with _writing(model):
                    _remove(partial)
                with open(copy, "rb") as source:
                    checksum = _write(model, partial, _blocks(source))
        except OSError as error:
            log_step("MODEL_STORE", f"{copy} can't be read: {error}")
            checksum = None
        if checksum != model["sha256"]:
            log_step("MODEL_STORE", f"{copy} isn't the expected {model['file']}: not used")
            _refused.add(mark)
            return False
        with _writing(model):
            os.replace(partial, model_path(model))
    return True


def take_over_all() -> None:
    """At the engine's start: afterwards the cache can be deleted. Costs a look at two files once they are here."""
    for model in (ALIGNER, FCPE):
        try:
            take_over(model)
        except Exception as error:   # it is tried again, and said, when a song needs the model
            log_step("MODEL_STORE", str(error))


def fetch(model: dict) -> str:
    """The model's file, for who wants to load it: downloaded if it has to be and nobody wants to be asked first."""
    found = take_over(model)
    if found:
        return found
    from services import downloads
    downloads.require_model(model)
    return download(model)


def download(model: dict, on_progress: Optional[Callable[[int, int], None]] = None) -> str:
    """`fetch` for who was asked to download it: the setup, or somebody who said yes to it. `on_progress(done, total)`
    in bytes; what it raises ends the download."""
    with _lock(model):
        found = take_over(model)
        if found:
            return found
        with _incoming(model) as partial:
            with urllib.request.urlopen(url(model), timeout=60) as answer:
                checksum = _write(model, partial, _blocks(answer), on_progress)
            if checksum != model["sha256"]:
                raise ModelUnavailable(f"The download of {model['file']} is damaged or was cut off (checksum mismatch). Try again.")
            with _writing(model):
                os.replace(partial, model_path(model))
        return model_path(model)


def url(model: dict) -> str:
    return f"https://huggingface.co/{model['repo']}/resolve/{model['revision']}/{model['file']}"
