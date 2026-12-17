"""What the engine knows about how sure a finished draft is. Numbers only: the chart isn't changed by it."""

import copy

import numpy as np
import pytest

from services.quality_notes import quality_notes


def syllable(text, start, end, line, **more):
    return {"syllable": text, "start": start, "end": end, "line_index": line, "method": "ctc", "confidence": 0.8,
            "low_confidence": False, **more}


def song(lines):
    """`lines`: syllables per line, each half a second long, a second between lines."""
    out, at = [], 0.0
    for line, count in enumerate(lines):
        for _ in range(count):
            out.append(syllable("la", at, at + 0.5, line))
            at += 0.5
        at += 1.0
    return out


def voice(*sung, seconds=100.0):
    times = np.arange(0, seconds, 0.01)
    on = np.zeros(len(times), bool)
    for start, end in sung:
        on |= (times >= start) & (times < end)
    return {"times": times, "midi_notes": np.where(on, 60.0, 0.0), "confidences": on.astype(float)}


TEMPO = {"bpm": 480.0, "heard": [120.0, 60.0, 121.0]}


def notes(timings, pitch=None, tempo=TEMPO, chart_bpm=480.0, game_found=0):
    return quality_notes(timings, pitch if pitch is not None else voice((0, 100)), tempo, chart_bpm, game_found)


def test_the_share_of_syllables_per_method():
    timings = song([4, 4])
    for timing in timings[:2]:
        timing["method"] = "interpolated"
    timings.insert(1, syllable("~ ", 0.4, 0.5, 0))   # a held note isn't a syllable of its own
    found = notes(timings, game_found=7)
    assert found["methods"] == {"ctc": 0.75, "interpolated": 0.25}
    assert (found["syllables"], found["notes"], found["game_notes"]) == (8, 9, 7)


def test_lines_the_aligner_was_unsure_about_have_their_number():
    timings = song([3, 4, 2])
    for timing in timings[3:5]:
        timing.update(low_confidence=True, confidence=0.1)
    found = notes(timings)
    assert found["low_confidence"] == {"syllables": 2, "share": 0.222, "lines": [
        {"line": 2, "start_ms": 2500, "syllables": 4, "low": 2, "confidence": 0.1}]}


def test_a_word_whisperx_did_not_hear_is_unsure_too():
    timings = song([2, 2])
    for timing, confidence in zip(timings, (0.9, 0.4, 0.9, 0.8)):
        del timing["low_confidence"]
        timing.update(method="whisperx", confidence=confidence)
    assert [(x["line"], x["low"]) for x in notes(timings)["low_confidence"]["lines"]] == [(1, 1)]


def test_a_line_far_longer_than_the_rest():
    assert notes(song([5, 6, 7, 5]))["lines"] == {"count": 4, "median": 5.5, "longest": 7, "long": []}
    found = notes(song([5, 6, 19, 5]))["lines"]
    assert found["long"] == [{"line": 3, "start_ms": 7500, "syllables": 19}]


def test_whispers_whole_passages_as_lines():
    """The real case: the whole song in two lines. Neither is longer than the rest, both are longer than any sung line."""
    assert [line["line"] for line in notes(song([70, 85]))["lines"]["long"]] == [1, 2]


def test_singing_without_a_note_and_notes_without_singing():
    timings = song([4])    # 0 to 2 s
    found = notes(timings, voice((0, 1), (10, 14), (20, 20.5)))["voice"]
    assert found == {"sung_sec": 5.5, "without_note_sec": 4.5, "notes_without_voice": 2,
                     "longest_gap": {"start_ms": 10000, "end_ms": 14000}}
    assert notes(timings, voice((0, 2)))["voice"]["longest_gap"] is None


def test_breaths_do_not_end_a_gap():
    found = notes(song([4]), voice((0, 2), (10, 12), (12.5, 15)))["voice"]
    assert found["longest_gap"] == {"start_ms": 10000, "end_ms": 15000}


@pytest.mark.parametrize("detected, chart, factor, refined", [
    (480.0, 480.0, 1, False), (340.0, 680.0, 2, False), (340.0, 682.4, 2, True), (720.0, 720.0, 1, False)])
def test_the_tempo_and_what_was_done_to_it(detected, chart, factor, refined):
    tempo = notes(song([4]), tempo={"bpm": detected, "heard": [detected / 4]}, chart_bpm=chart)["tempo"]
    assert (tempo["song_bpm"], tempo["chart_bpm"], tempo["chart_factor"], tempo["refined"]) == (detected / 4, chart, factor, refined)


def test_the_beat_trackers_heard_half_or_double():
    tempo = notes(song([4]))["tempo"]
    assert tempo["heard"] == [120.0, 60.0, 121.0]
    assert (tempo["halved"], tempo["doubled"]) == (0, 1)
    assert notes(song([4]), tempo={"bpm": 480.0, "heard": [240.0, 240.0]})["tempo"]["halved"] == 2
    old = notes(song([4]), tempo={"bpm": 480.0})["tempo"]     # kept by a version that didn't note it
    assert old["heard"] is None and old["halved"] is None


def test_it_changes_nothing_and_survives_an_empty_song():
    timings = song([3, 3])
    before = copy.deepcopy(timings)
    notes(timings)
    assert timings == before
    assert notes([])["syllables"] == 0
    rap = [syllable("yo", 0, 1, 0, is_rap=True, method=None)]
    assert notes(rap)["methods"] == {"unknown": 1.0}
