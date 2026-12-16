"""Comparing the outputs of two engine runs: exactly (replay) and within the runs' own spread (live)."""

import json

import pytest

from eval.compare import (compare_to_spread, comparison_table, distance, exact_differences, spread, spread_table,
                          syllables, value_differences)


def note(text, start, end, pitch=60, method="ctc"):
    return {"syllable": text, "start": start, "end": end, "pitch": pitch, "method": method}


def run(notes, bpm=300.0, gap=1000, state="ready"):
    return {"state": state, "result": {"syllable_timings": notes, "bpm": bpm, "gap_ms": gap}}


def shifted(seconds, **changes):
    return run([note("hel", 1 + seconds, 1.5 + seconds), note("lo ", 1.5 + seconds, 2 + seconds)], **changes)


def save(folder, result, chart=b"#TITLE:x\r\n: 0 1 60 a\r\n"):
    folder.mkdir()
    (folder / "chart.txt").write_bytes(chart)
    (folder / "result.json").write_text(json.dumps(result))
    return str(folder)


def test_identical_outputs_have_no_differences(tmp_path):
    assert exact_differences(save(tmp_path / "a", shifted(0)), save(tmp_path / "b", shifted(0))) == []


def test_a_changed_byte_and_a_changed_timing_are_both_reported(tmp_path):
    first = save(tmp_path / "a", shifted(0))
    second = save(tmp_path / "b", shifted(0.001), chart=b"#TITLE:x\n: 0 1 60 a\n")   # other line endings
    found = exact_differences(first, second)
    assert found[0] == "chart.txt: differs"
    assert any(d.startswith("result.syllable_timings[0].start: 1 ≠ 1.001") for d in found)


def test_a_file_only_one_run_wrote_is_a_difference(tmp_path):
    first, second = save(tmp_path / "a", shifted(0)), save(tmp_path / "b", shifted(0))
    (tmp_path / "b" / "pitches.mid").write_bytes(b"MThd")
    assert exact_differences(first, second) == ["pitches.mid: only in the second"]


@pytest.mark.parametrize(("a", "b", "expected"), [
    ({"x": 1}, {"x": 1.0}, ["x: 1 ≠ 1.0"]),
    ([1, 2], [1], [": 2 ≠ 1 entries"]),
    ({"x": 1}, {"y": 1}, ["x: only in the first", "y: only in the second"]),
])
def test_value_differences_are_strict(a, b, expected):
    assert value_differences(a, b) == expected


def test_melisma_notes_belong_to_their_syllable():
    notes = [note("sun", 1, 2, 60), note("~", 2, 3, 62), note("~ ", 3, 4, 64), note("is ", 4, 5, 65)]
    assert syllables(notes) == [{"text": "sun", "start": 1, "end": 4, "pitch": 60},
                                {"text": "is", "start": 4, "end": 5, "pitch": 65}]


def test_distance_counts_syllables_not_notes():
    plain = run([note("sun ", 1, 4, 60)])
    split = run([note("sun", 1.1, 2, 62), note("~ ", 2, 4.02, 60)])
    found = distance(plain, split)
    assert (found["notes"], found["pitch_changed_pct"]) == (1, 100)
    assert found["onset_max_ms"] == pytest.approx(100) and found["offset_max_ms"] == pytest.approx(20)


def test_spread_is_the_largest_distance_between_two_runs():
    found = spread([shifted(0), shifted(0.01), shifted(-0.02, bpm=301.5)])
    assert found["unstable"] == []
    assert found["measures"]["onset_max_ms"] == pytest.approx(30)
    assert found["measures"]["bpm"] == pytest.approx(1.5)


def test_candidate_within_the_spread_passes_and_outside_fails():
    baseline = [shifted(0), shifted(0.02)]
    assert compare_to_spread(shifted(0.035), baseline)["problems"] == []
    problems = compare_to_spread(shifted(0.05), baseline)["problems"]
    assert len(problems) == 4 and problems[0].startswith("onset mean ms: 30.000, the baseline moves by 20.000")


def test_a_measure_that_never_moves_allows_no_change():
    assert compare_to_spread(shifted(0), [shifted(0), shifted(0)])["problems"] == []
    assert compare_to_spread(shifted(0, gap=1001), [shifted(0), shifted(0)])["problems"] == \
        ["GAP ± ms: 1.000, the baseline moves by 0.000"]


@pytest.mark.parametrize(("candidate", "named"), [
    (run([note("hel", 1, 1.5), note("lo ", 1.5, 2), note("you ", 2, 3)]), "syllables"),
    (run([note("hel", 1, 1.5, method="whisperx"), note("lo ", 1.5, 2, method="whisperx")]), "engine"),
    ({"state": "failed", "result": {}}, "state"),
])
def test_other_syllables_engine_or_state_fail(candidate, named):
    assert any(p.startswith(named) for p in compare_to_spread(candidate, [shifted(0), shifted(0)])["problems"])


def test_a_song_that_fails_in_every_run_compares_equal():
    failed = {"state": "failed", "result": {}}
    assert compare_to_spread(failed, [failed, failed]) == {"problems": [], "measures": {}}


def test_an_unstable_baseline_is_named():
    runs = [shifted(0), run([note("hello ", 1, 2)])]
    assert spread(runs)["unstable"] == ["syllables"]
    assert "isn't stable" in compare_to_spread(shifted(0), runs)["problems"][0]


def test_tables_have_one_row_per_song():
    runs = [shifted(0), shifted(0.01)]
    assert "| Song | 0 | 10.0 |" in spread_table({"Song": spread(runs)})
    assert "| Song | ok |" in comparison_table({"Song": compare_to_spread(runs[0], runs)})
