"""The chart BPM: the detected UltraStar BPM brought near 600 by doubling or halving."""

import pytest


@pytest.mark.parametrize("bpm, expected", [
    (356, 712),      # Ben Harper (89 musical): doubled, a beat 21 ms instead of 42 ms
    (494, 494),      # Robert Post (123.5): already near 600
    (300, 600), (240, 480), (430, 430), (800, 800), (1040, 520), (180, 720),
])
def test_chart_bpm_lands_near_600_by_doubling_or_halving(bpm, expected):
    from services.bpm_detection import chart_bpm
    assert chart_bpm(bpm) == expected


def test_chart_bpm_keeps_a_missing_bpm():
    from services.bpm_detection import chart_bpm
    assert chart_bpm(0) == 0


@pytest.fixture
def tone(tmp_path):
    import numpy as np
    import soundfile
    path = tmp_path / "tone.wav"
    soundfile.write(path, 0.3 * np.sin(2 * np.pi * 440 * np.arange(5 * 22050) / 22050), 22050)
    return str(path)


def test_audio_without_a_tempo_is_an_error_not_an_endless_loop(tone, monkeypatch):
    from services import bpm_detection
    monkeypatch.setattr(bpm_detection, "_detect_bpm_essentia", lambda path: [])
    monkeypatch.setattr(bpm_detection, "_detect_bpm_librosa", lambda y, sr: [("beat_track", 0.0), ("regression", float("inf"))])
    with pytest.raises(ValueError, match="No tempo was found"):
        bpm_detection.detect_bpm(tone)


def test_a_method_that_hears_no_beat_leaves_the_tempo_to_the_others(tone, monkeypatch):
    from services import bpm_detection
    monkeypatch.setattr(bpm_detection, "_detect_bpm_essentia", lambda path: [])
    monkeypatch.setattr(bpm_detection, "_detect_bpm_librosa", lambda y, sr: [("beat_track", 0.0), ("start120", 61.0)])
    assert bpm_detection.detect_bpm(tone) == 488   # 61 → 122, × 4


def test_a_plain_tone_ends_one_way_or_the_other(tone):
    from services.bpm_detection import detect_bpm
    try:
        assert detect_bpm(tone) > 0
    except ValueError as error:
        assert "No tempo" in str(error)
