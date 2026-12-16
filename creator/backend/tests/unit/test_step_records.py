"""What a step leaves behind, when it is reused, and how the queue's list shows it."""

import json

import numpy as np
import pytest

from services import step_records
from services.step_records import StepRecords, digest, is_open, lyrics_are_the_users, summary
from utils.logger import log_step


@pytest.fixture
def make(tmp_path):
    """Records of one session, as after a restart: the session goes through JSON each time."""
    session = {"id": "song"}

    def records(rerun=None):
        stored = json.loads(json.dumps(session, default=str))
        session.clear()
        session.update(stored)
        return StepRecords(session, str(tmp_path / "steps"), lambda: None, rerun)
    records.session = session
    records.folder = tmp_path / "steps"
    return records


def test_a_step_is_reused_after_a_restart_while_its_settings_and_inputs_are_the_same(make):
    runs = []
    def work():
        runs.append(1)
        return {"bpm": 121.3, "beat_phase_sec": 0.25}
    ask = lambda settings, inputs, reuse=True: make().run("tempo", settings, inputs, work, reuse=reuse)

    first = ask({}, {"vocals": [1, 2]})
    assert ask({}, {"vocals": [1, 2]}) == first and len(runs) == 1
    assert make.session["steps"]["tempo"]["reused"]
    ask({}, {"vocals": [1, 3]})
    assert len(runs) == 2
    ask({"x": 1}, {"vocals": [1, 3]})
    assert len(runs) == 3
    ask({"x": 1}, {"vocals": [1, 3]}, reuse=False)
    assert len(runs) == 4


def test_a_step_asked_for_runs_again_once(make):
    rerun = ["tempo"]
    values = iter((1, 2, 3))
    work = lambda: {"bpm": next(values)}
    make().run("tempo", {}, {}, work, reuse=True)
    assert make(rerun).run("tempo", {}, {}, work, reuse=True) == {"bpm": 2}
    assert rerun == []
    assert make(rerun).run("tempo", {}, {}, work, reuse=True) == {"bpm": 2}


def test_the_pitch_track_comes_back_exactly(make):
    pitch = {"times": np.linspace(0, 3, 301), "frequencies": np.array([np.nan, 220.1234567], dtype=np.float32),
             "voiced": np.array([False, True]), "method": "fcpe", "hop": 0.01}
    make().run("pitch", {"engine": "fcpe"}, {}, lambda: pitch, reuse=True)
    back = make().run("pitch", {"engine": "fcpe"}, {}, lambda: pytest.fail("ran again"), reuse=True)
    assert list(back) == list(pitch)
    for key, value in pitch.items():
        if isinstance(value, np.ndarray):
            assert back[key].dtype == value.dtype
            np.testing.assert_array_equal(back[key], value)
        else:
            assert back[key] == value


def test_timings_are_kept_in_a_file_and_a_damaged_one_means_running_again(make):
    timings = {"timings": [{"syllable": "żół ", "start": 1.0000000000000002}], "bpm": 600.0}
    make().run("align", {}, {}, lambda: timings, reuse=True)
    assert make.session["steps"]["align"]["output"] == {"file": "align.json"}
    assert make().run("align", {}, {}, lambda: pytest.fail("ran again"), reuse=True) == timings
    (make.folder / "align.json").write_text("{")
    assert make().run("align", {}, {}, lambda: {"timings": []}, reuse=True) == {"timings": []}


def test_an_output_that_cannot_be_kept_does_not_fail_the_step(make):
    odd = {"bpm": object()}
    assert make().run("tempo", {}, {}, lambda: odd, reuse=True) is odd
    assert make.session["steps"]["tempo"]["state"] == "done"
    assert make().run("tempo", {}, {}, lambda: {"bpm": 1}, reuse=True) == {"bpm": 1}


def test_a_failed_step_keeps_the_reason_its_log_lines_and_what_it_had_to_redo(make):
    records = make(rerun := ["align"])
    log_step("TEST", "before the step")
    def work():
        log_step("ALIGN", "no speech found")
        raise RuntimeError("nothing to align")
    with pytest.raises(RuntimeError):
        records.run("align", {"engine": "ctc"}, {}, work, reuse=True)
    record = make.session["steps"]["align"]
    assert (record["state"], record["error"], rerun) == ("failed", "nothing to align", ["align"])
    assert any("no speech found" in line for line in record["log"])
    assert not any("before the step" in line for line in record["log"])
    row = next(row for row in summary(make.session) if row["step"] == "align")
    assert (row["state"], row["error"], bool(row["log"])) == ("failed", "nothing to align", True)


def test_the_steps_of_a_song_in_the_list():
    session = {"original_audio": "a.wav", "vocal_audio": "v.wav",
               "step_settings": {"lyrics": {"source": "text", "text": "la " * 999}},
               "steps": {"separate": {"state": "done", "settings": {"engine": "demucs"}, "started": 10, "finished": 12.34},
                         "lyrics": {"state": "failed", "settings": {"source": "lrclib"}, "error": "No match",
                                    "started": 13, "finished": 14}}}
    rows = {row["step"]: row for row in summary(session)}
    assert list(rows) == ["download", "separate", "lyrics", "tempo", "pitch", "align", "notes", "write"]
    assert rows["download"]["state"] == "done"      # an uploaded file
    assert (rows["separate"]["state"], rows["separate"]["seconds"]) == ("done", 2.3)
    assert (rows["lyrics"]["state"], rows["lyrics"]["error"]) == ("failed", "No match")
    assert rows["align"]["state"] == "waiting"
    session["lyrics"] = "typed by hand"             # in Step 2, after the queue failed
    row = next(row for row in summary(session) if row["step"] == "lyrics")
    assert row["state"] == "done" and row["error"] is None
    session["processing_queue"] = {"rerun": ["separate"]}
    row = summary(session)[1]
    assert row["state"] == "waiting" and "text" not in json.dumps(summary(session)[2]["settings"])


def test_whose_lyrics_they_are():
    session = {"lyrics": "found", "steps": {"lyrics": {"state": "done", "output_hash": digest("found")}}}
    assert not lyrics_are_the_users(session)
    session["lyrics"] = "corrected"
    assert lyrics_are_the_users(session)
    session["processing_queue"] = {"rerun": ["lyrics"], "lyrics_before": digest("corrected")}
    assert not lyrics_are_the_users(session) and is_open(session, "lyrics")
    session["lyrics"] = "typed while the retry had failed"
    assert not is_open(session, "lyrics")


def test_writing_leaves_the_old_file_when_it_is_interrupted(tmp_path):
    path = tmp_path / "steps" / "align.json"
    step_records._write(str(path), lambda f: f.write(b"old"))
    def stop(f):
        f.write(b"ne")
        raise KeyboardInterrupt
    with pytest.raises(KeyboardInterrupt):
        step_records._write(str(path), stop)
    assert path.read_bytes() == b"old" and [p.name for p in path.parent.iterdir()] == ["align.json"]
