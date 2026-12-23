"""The list of everything the engine downloads: complete, and right about what a song needs."""

import asyncio
import importlib.util
import os
import re

import pytest
from fastapi import HTTPException

import main
from services import downloads, model_store
from services.pipeline_steps import WHISPER_MODELS


@pytest.fixture(autouse=True)
def nothing_here(tmp_path, monkeypatch):
    """No models on this computer, whatever is in the caches of whoever runs the tests."""
    monkeypatch.setattr(downloads, "_hf_hub", lambda: str(tmp_path / "hub"))
    monkeypatch.setenv("TORCH_HOME", str(tmp_path / "torch"))
    monkeypatch.setattr(main, "MODELS_DIR", str(tmp_path / "models"))
    monkeypatch.setattr(model_store, "MODELS_DIR", str(tmp_path / "models"))
    monkeypatch.setattr(main, "TOOLS_DIR", str(tmp_path / "tools"))
    return tmp_path


def ask(**choices):
    return {entry["id"]: entry for entry in asyncio.run(main.setup_downloads(**choices))["downloads"]}


def test_every_word_model_of_the_installed_whisperx_is_listed():
    spec = importlib.util.find_spec("whisperx")   # its source only: importing it takes seconds
    if spec is None:
        pytest.skip("WhisperX isn't installed")
    with open(os.path.join(os.path.dirname(spec.origin), "alignment.py"), encoding="utf-8") as f:
        source = f.read()
    torch_part, hf_part = (source.split(name + " = {")[1].split("}")[0] for name in
                           ("DEFAULT_ALIGN_MODELS_TORCH", "DEFAULT_ALIGN_MODELS_HF"))
    from_hf = dict(re.findall(r'"(\w+)": ["\']([^"\']+)["\']', hf_part))
    listed = {language: name for language, (name, _, _) in downloads.WORD_MODELS.items()}
    assert {language: name for language, name in listed.items() if "/" in name} == from_hf
    assert {language for language, name in listed.items() if "/" not in name} == set(re.findall(r'"(\w+)":', torch_part))


def test_whisper_models_are_those_the_presets_mean():
    assert set(downloads.WHISPER_OF_PRESET) == set(WHISPER_MODELS)
    for preset, model in downloads.WHISPER_OF_PRESET.items():
        assert main._resolve_transcribe_model_name(preset) == model


def test_the_whole_list_says_for_each_what_it_is():
    entries = asyncio.run(main.setup_downloads())["downloads"]
    assert len({entry["id"] for entry in entries}) == len(entries)
    for entry in entries:
        assert entry["bytes"] > 0 and entry["licence"] and entry["used_for"] and entry["source"].startswith("https://"), entry
    assert {entry["id"] for entry in entries if entry["in_setup"]} == {
        "demucs", "whisper-medium", "words-en", "aligner", "fcpe", "game"}
    assert {entry["id"] for entry in entries if entry["non_commercial"]} >= {"aligner", "game", "words-de"}


def test_a_song_with_the_defaults_needs_only_the_setup():
    assert all(entry["in_setup"] for entry in ask(language="pl").values())


def test_lyrics_from_whisper_need_the_word_models_of_the_songs_languages():
    asked = ask(language="pl", language2="de", lyrics="whisper", model="large-v3")
    extra = {id for id, entry in asked.items() if not entry["in_setup"]}
    assert extra == {"whisper-large-v3", "punkt_tab", "words-pl", "words-de"}


def test_a_language_whisperx_has_no_word_model_for():
    assert "punkt_tab" in ask(language="sw", lyrics="whisper") and "words-sw" not in ask(language="sw", lyrics="whisper")


def test_the_other_choices():
    assert "roformer" in ask(language="en", separate="roformer")
    assert {"punkt_tab", "words-fr"} <= set(ask(language="fr", align="legacy"))
    assert {"yt-dlp", "quickjs"} <= set(ask(language="en", lyrics="youtube")) & set(ask(language="en", youtube=True))
    assert not {"yt-dlp", "punkt_tab"} & set(ask(language="en", lyrics="text"))


def test_a_choice_that_does_not_exist():
    with pytest.raises(HTTPException) as refused:
        ask(language="en", separate="spleeter")
    assert refused.value.status_code == 400


def test_installed_means_a_finished_download(nothing_here):
    name, size, _ = downloads.WORD_MODELS["pl"]
    folder = nothing_here / "hub" / ("models--" + name.replace("/", "--"))
    (folder / "blobs").mkdir(parents=True)
    with open(folder / "blobs" / "abc.incomplete", "wb") as f:
        f.truncate(size)
    assert not downloads.word_model("pl")["installed"]
    (folder / "snapshots" / "rev").mkdir(parents=True)
    (folder / "blobs" / "abc.incomplete").rename(folder / "snapshots" / "rev" / "pytorch_model.bin")
    assert downloads.word_model("pl")["installed"]
