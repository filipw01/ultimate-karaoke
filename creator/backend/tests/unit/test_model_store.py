"""The aligner and FCPE: from who made them or from a cache, checked, and then the app's own."""

import errno
import hashlib
import io
import os
import shutil

import pytest

import main
from services import downloads, model_store as store, pitch_detection, syllable_alignment
from services.downloads import DownloadNeeded

DATA = b"model bytes" * 1000
OLD_COPY = "models--Somebody--copies-of-models"
ORIGINAL = "models--someone--model"


@pytest.fixture
def model(tmp_path, monkeypatch):
    monkeypatch.setattr(store, "MODELS_DIR", str(tmp_path / "data" / "models"))
    monkeypatch.setattr(downloads, "_hf_hub", lambda: str(tmp_path / "hub"))
    monkeypatch.setattr(store, "_refused", set())
    monkeypatch.setattr(store.urllib.request, "urlopen", lambda *a, **k: pytest.fail("asked the network"))
    return {"id": "fcpe", "folder": "model-abc", "file": "m.onnx", "repo": "someone/model", "revision": "abc",
            "bytes": len(DATA), "sha256": hashlib.sha256(DATA).hexdigest()}


def cached(tmp_path, model, repo=ORIGINAL, data=DATA, inside=""):
    """A file as huggingface_hub keeps it: a blob, and a link to it from the snapshot. Returns the blob."""
    blob = tmp_path / "hub" / repo / "blobs" / model["sha256"]
    link = tmp_path / "hub" / repo / "snapshots" / "rev" / inside / model["file"]
    blob.parent.mkdir(parents=True)
    link.parent.mkdir(parents=True)
    blob.write_bytes(data)
    link.symlink_to(os.path.relpath(blob, link.parent))
    return blob


def online(monkeypatch, data=DATA):
    asked = []
    monkeypatch.setattr(store.urllib.request, "urlopen", lambda url, timeout: asked.append(url) or io.BytesIO(data))
    return asked


def files(tmp_path):
    return [p.name for p in (tmp_path / "data").rglob("*") if not p.is_dir()]


@pytest.mark.parametrize("repo, inside", [(OLD_COPY, "m"), (ORIGINAL, "")])
def test_a_copy_in_the_cache_is_taken_over_without_the_network(tmp_path, model, repo, inside):
    blob = cached(tmp_path, model, repo, inside=inside)
    assert store.is_here(model) and store.own_file(model) is None
    path = store.fetch(model)
    assert path == str(tmp_path / "data/models/model-abc/m.onnx")
    assert os.path.samefile(path, blob) and not os.path.islink(path)   # the real file, without taking its space again
    assert files(tmp_path) == ["m.onnx"]


def test_then_the_cache_is_not_needed(tmp_path, model):
    cached(tmp_path, model)
    store.fetch(model)
    shutil.rmtree(tmp_path / "hub")
    assert store.is_here(model)
    with open(store.fetch(model), "rb") as f:
        assert f.read() == DATA


def test_a_snapshot_without_a_blob_counts_too(tmp_path, model):
    """As on Windows."""
    blob = cached(tmp_path, model)
    link = tmp_path / "hub" / ORIGINAL / "snapshots/rev/m.onnx"
    link.unlink()
    blob.rename(link)
    assert os.path.samefile(store.fetch(model), link)


def test_it_is_copied_where_no_hard_link_can_be_made(tmp_path, model, monkeypatch):
    blob = cached(tmp_path, model)

    def refuse(*args):
        raise OSError(errno.EXDEV, "Invalid cross-device link")
    monkeypatch.setattr(store.os, "link", refuse)
    path = store.fetch(model)
    assert not os.path.samefile(path, blob) and open(path, "rb").read() == DATA
    assert files(tmp_path) == ["m.onnx"]


@pytest.mark.parametrize("data", [DATA[:-1], b"", b"x" * len(DATA)])
def test_a_wrong_copy_is_not_used_and_not_changed(tmp_path, model, monkeypatch, data):
    blob = cached(tmp_path, model, data=data)
    assert store.take_over(model) is None
    assert files(tmp_path) == [] and not store.is_here(model) and blob.read_bytes() == data
    asked = online(monkeypatch)
    store.fetch(model)
    assert len(asked) == 1 and store.own_file(model) and blob.read_bytes() == data


def test_a_right_copy_beside_a_wrong_one_is_found(tmp_path, model):
    cached(tmp_path, model, "models--a--wrong", data=b"x" * len(DATA))
    right = cached(tmp_path, model, "models--b--right")
    assert os.path.samefile(store.fetch(model), right)


def test_it_is_downloaded_from_who_made_it(tmp_path, model, monkeypatch):
    asked, seen = online(monkeypatch), []
    store.download(model, lambda done, total: seen.append((done, total)))
    assert asked == ["https://huggingface.co/someone/model/resolve/abc/m.onnx"]
    assert seen[-1] == (len(DATA), len(DATA)) and files(tmp_path) == ["m.onnx"]
    store.download(model)
    assert len(asked) == 1


def test_the_real_ones_are_the_originals():
    assert [store.url(m) for m in (store.ALIGNER, store.FCPE)] == [
        "https://huggingface.co/tuneperfect/tunestudio-aligner/resolve/4c6edce202fae335e6239c09ea17ecddcf29b42e/aligner.onnx",
        "https://huggingface.co/tuneperfect/fcpe-onnx/resolve/f99224c40e48c8c84fa9935ff2cc6c3e92ec6ccf/fcpe.onnx"]


@pytest.mark.parametrize("data", [DATA[:-1], b"x" * len(DATA)])
def test_a_wrong_download_is_refused(tmp_path, model, monkeypatch, data):
    online(monkeypatch, data)
    with pytest.raises(store.ModelUnavailable, match="damaged or was cut off"):
        store.fetch(model)
    assert files(tmp_path) == []


def test_a_download_can_be_stopped(tmp_path, model, monkeypatch):
    online(monkeypatch)

    def stop(done, total):
        raise downloads.Cancelled()
    with pytest.raises(downloads.Cancelled):
        store.download(model, stop)
    assert files(tmp_path) == []


def test_what_an_ended_engine_left_does_not_harm_the_cache(tmp_path, model, monkeypatch):
    """Ended between the link and its name: the .part is the cache's own file."""
    blob = cached(tmp_path, model)
    folder = tmp_path / "data/models/model-abc"
    folder.mkdir(parents=True)
    os.link(blob, folder / "m.onnx.part")
    monkeypatch.setattr(store, "_cached", lambda model: iter(()))
    online(monkeypatch, b"something else")
    with pytest.raises(store.ModelUnavailable):
        store.download(model)
    assert blob.read_bytes() == DATA and files(tmp_path) == []


def test_a_folder_that_can_not_be_written_is_said(tmp_path, model):
    cached(tmp_path, model)
    (tmp_path / "data").write_text("a file where the folder should be")
    with pytest.raises(store.ModelUnavailable, match="m.onnx couldn't be saved in .*model-abc: "):
        store.fetch(model)


def test_a_full_disk_is_said_and_leaves_nothing(tmp_path, model, monkeypatch):
    online(monkeypatch)

    def full(fd):
        raise OSError(errno.ENOSPC, os.strerror(errno.ENOSPC))
    monkeypatch.setattr(store.os, "fsync", full)
    with pytest.raises(store.ModelUnavailable, match="No space left on device"):
        store.fetch(model)
    assert files(tmp_path) == []


def test_that_error_is_shown_and_no_worse_engine_steps_in(monkeypatch):
    from services import forced_alignment

    def broken(*args, **kwargs):
        raise store.ModelUnavailable("The model couldn't be saved")
    monkeypatch.setattr(pitch_detection, "detect_pitches_fcpe", broken)
    monkeypatch.setattr(forced_alignment, "align_lyrics", broken)
    with pytest.raises(store.ModelUnavailable):
        pitch_detection.detect_pitches("x.wav")
    with pytest.raises(store.ModelUnavailable):
        syllable_alignment.align_syllables("x.wav", "la", engine="ctc")


def test_looking_reads_no_file(tmp_path, model, monkeypatch):
    cached(tmp_path, model)
    monkeypatch.setattr(store, "_sha256", lambda path: pytest.fail("read it all"))
    assert store.is_here(model)
    monkeypatch.undo()


def test_an_engine_that_asks_first_takes_a_copy_and_asks_for_a_download(tmp_path, model, monkeypatch):
    monkeypatch.setattr(downloads, "asking", True)
    monkeypatch.setattr(store, "FCPE", model)
    with pytest.raises(DownloadNeeded) as needed:
        store.fetch(model)
    assert [entry["id"] for entry in needed.value.downloads] == ["fcpe"]
    cached(tmp_path, model, data=b"x" * len(DATA))   # of the right size only: seen to be wrong, then asked for
    with pytest.raises(DownloadNeeded):
        store.fetch(model)
    shutil.rmtree(tmp_path / "hub")
    cached(tmp_path, model, OLD_COPY)
    assert store.fetch(model)


def test_the_engine_takes_both_over_at_its_start(tmp_path, model, monkeypatch):
    other = {**model, "folder": "other", "file": "o.onnx", "sha256": "0" * 64}
    monkeypatch.setattr(store, "ALIGNER", other)   # not here: no download, no error
    monkeypatch.setattr(store, "FCPE", model)
    cached(tmp_path, model)
    store.take_over_all()
    assert files(tmp_path) == ["m.onnx"]


def test_the_list_of_models_shows_the_own_ones_and_what_is_left_in_the_cache(tmp_path, model, monkeypatch):
    monkeypatch.setattr(store, "FCPE", model)
    cached(tmp_path, model, OLD_COPY)

    def listed():
        return {entry["path"]: entry for entry in main._get_model_info() if str(tmp_path) in entry["path"]}
    repo, own = str(tmp_path / "hub" / OLD_COPY), str(tmp_path / "data/models/model-abc")
    assert set(listed()) == {repo} and listed()[repo]["in_use"]
    store.fetch(model)
    assert set(listed()) == {repo, own} and not listed()[repo]["in_use"]
    assert listed()[own]["name"] == "Pitch model (FCPE)" and listed()[own]["size"] == len(DATA)


def test_a_download_of_the_list_shows_its_progress(tmp_path, model, monkeypatch):
    monkeypatch.setattr(store, "FCPE", model)
    monkeypatch.setattr(pitch_detection, "FCPE_MODEL", model)
    online(monkeypatch)
    running = downloads.start("fcpe", main.MODELS_DIR, main.TOOLS_DIR)
    assert running.finished.wait(5) and running.error is None and running.done == len(DATA)
    assert downloads.fcpe()["installed"] and downloads.fcpe()["source"] == "https://huggingface.co/someone/model"
