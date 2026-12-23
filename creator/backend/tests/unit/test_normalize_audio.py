"""Audio comes in at any rate and is kept at 44.1 kHz stereo, also when it has the right format already."""

import json
import os
import shutil
import subprocess

import pytest

import main

pytestmark = pytest.mark.skipif(not (shutil.which("ffmpeg") and shutil.which("ffprobe")), reason="needs ffmpeg")

NORMALIZE = {"wav": main._normalize_audio_to_wav, "mp3": main._normalize_audio_to_mp3}


def tone(path, rate, *more):
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"sine=440:duration=2:sample_rate={rate}", *more,
                    str(path)], check=True)
    return str(path)


def stream(path):
    shown = subprocess.run(["ffprobe", "-v", "error", "-show_streams", "-print_format", "json", path],
                           capture_output=True, text=True, check=True)
    return json.loads(shown.stdout)["streams"][0]


@pytest.mark.parametrize("ext, codec", [("wav", "pcm_s16le"), ("mp3", "mp3")])
def test_48_khz_becomes_44100_under_the_same_name(tmp_path, ext, codec):
    path = tone(tmp_path / f"Song.{ext}", 48000)
    assert NORMALIZE[ext](path, f"Song.{ext}") == (path, f"Song.{ext}")
    made = stream(path)
    assert (made["sample_rate"], made["channels"], made["codec_name"]) == ("44100", 2, codec)
    assert float(made["duration"]) == pytest.approx(2, abs=0.06), "as long as before"
    assert os.listdir(tmp_path) == [f"Song.{ext}"], "nothing is left beside it"


@pytest.mark.parametrize("ext", ["wav", "mp3"])
def test_44100_is_left_as_it_is(tmp_path, ext):
    path = tone(tmp_path / f"Song.{ext}", 44100)
    before = (tmp_path / f"Song.{ext}").read_bytes()
    assert NORMALIZE[ext](path, f"Song.{ext}") == (path, f"Song.{ext}")
    assert (tmp_path / f"Song.{ext}").read_bytes() == before
    assert os.listdir(tmp_path) == [f"Song.{ext}"]


@pytest.mark.parametrize("ext, other", [("wav", "mp3"), ("mp3", "wav")])
def test_another_format_is_replaced_by_the_converted_file(tmp_path, ext, other):
    path = tone(tmp_path / f"Song.{other}", 48000)
    assert NORMALIZE[ext](path, f"Song.{other}") == (str(tmp_path / f"Song.{ext}"), f"Song.{ext}")
    assert stream(str(tmp_path / f"Song.{ext}"))["sample_rate"] == "44100"
    assert os.listdir(tmp_path) == [f"Song.{ext}"]


@pytest.mark.parametrize("way", ["fails", "takes too long"])
@pytest.mark.parametrize("ext", ["wav", "mp3"])
def test_a_failed_conversion_keeps_the_original(tmp_path, monkeypatch, ext, way):
    path = tone(tmp_path / f"Song.{ext}", 48000)
    before, run = (tmp_path / f"Song.{ext}").read_bytes(), subprocess.run

    def broken(command, **options):
        if command[0] != "ffmpeg":
            return run(command, **options)
        with open(command[-1], "wb") as half:
            half.write(b"half a file")
        if way == "takes too long":
            raise subprocess.TimeoutExpired(command, 120)
        return subprocess.CompletedProcess(command, 1, "", "No space left on device")

    monkeypatch.setattr(subprocess, "run", broken)
    assert NORMALIZE[ext](path, f"Song.{ext}") == (path, f"Song.{ext}")
    assert (tmp_path / f"Song.{ext}").read_bytes() == before
    assert os.listdir(tmp_path) == [f"Song.{ext}"]
