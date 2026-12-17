"""The step graph: what a change makes run again, and which settings there are."""

import pytest

from services.pipeline_steps import (NEEDS, STEPS, InvalidRetry, check_settings, dependents, effective_settings,
                                     merge_settings, to_rerun)


@pytest.fixture(autouse=True)
def no_engine_variables(monkeypatch):
    for name in ("ALIGNMENT_ENGINE", "PITCH_ENGINE", "NOTE_ENGINE", "MELISMA", "HOLD_NOTES", "TRIM_CONSONANTS"):
        monkeypatch.delenv(f"ULTRASTAR_{name}", raising=False)


def test_every_step_only_needs_steps_before_it():
    for step in STEPS:
        assert all(STEPS.index(need) < STEPS.index(step) for need in NEEDS[step])


# The table of the plan, section 6.3
@pytest.mark.parametrize(("from_step", "changes", "again"), [
    ("download", {}, STEPS),
    ("download", {"download": {"url": "https://youtu.be/abcdefghijk"}}, STEPS),
    ("separate", {"separate": {"engine": "roformer"}}, ("separate", "tempo", "pitch", "align", "notes", "write")),
    ("lyrics", {"lyrics": {"source": "text", "text": "la la"}}, ("lyrics", "align", "notes", "write")),
    ("lyrics", {"lyrics": {"language": "de"}}, ("lyrics", "align", "notes", "write")),
    ("align", {"align": {"engine": "legacy"}}, ("align", "notes", "write")),
    ("pitch", {"pitch": {"engine": "pyin"}}, ("pitch", "notes", "write")),
    ("notes", {"notes": {"melisma": False}}, ("notes", "write")),
    ("write", {}, ("write",)),
])
def test_what_runs_again(from_step, changes, again):
    assert to_rerun(from_step, None, changes) == list(again)


def test_lyrics_heard_by_whisper_depend_on_the_vocals():
    whisper = {"lyrics": {"source": "whisper"}}
    assert "lyrics" in to_rerun("separate", whisper)
    assert "lyrics" not in to_rerun("separate", {"lyrics": {"source": "text", "text": "la"}})
    assert to_rerun("align", None, {**whisper, "separate": {"engine": "roformer"}}) == \
        ["separate", "lyrics", "tempo", "pitch", "align", "notes", "write"]


def test_a_changed_setting_of_an_earlier_step_runs_that_step_too():
    assert to_rerun("notes", None, {"pitch": {"engine": "pyin"}}) == ["pitch", "notes", "write"]


def test_a_setting_that_stays_the_same_runs_nothing_extra():
    assert to_rerun("notes", None, {"align": {"engine": "ctc"}}) == ["notes", "write"]
    assert to_rerun("write", {"align": {"engine": "legacy"}}, {"align": {"engine": "legacy"}}) == ["write"]


def test_going_back_to_the_default_is_a_change():
    assert to_rerun("write", {"align": {"engine": "legacy"}}, {"align": {"engine": None}}) == ["align", "notes", "write"]


def test_dependents_of_nothing_is_nothing():
    assert dependents([]) == []


def test_defaults_come_from_the_environment_and_a_songs_own_setting_wins(monkeypatch):
    assert effective_settings("align", None) == {"engine": "ctc"}
    assert effective_settings("notes", None) == {"engine": "game", "melisma": True, "hold_notes": True,
                                                 "trim_consonants": True}
    monkeypatch.setenv("ULTRASTAR_ALIGNMENT_ENGINE", "legacy")
    monkeypatch.setenv("ULTRASTAR_PITCH_ENGINE", "pyin")
    monkeypatch.setenv("ULTRASTAR_NOTE_ENGINE", "fcpe")
    monkeypatch.setenv("ULTRASTAR_MELISMA", "off")
    assert effective_settings("align", None) == {"engine": "legacy"}
    assert effective_settings("align", {"align": {"engine": "ctc"}}) == {"engine": "ctc"}
    assert effective_settings("pitch", None) == {"engine": "pyin"}
    assert effective_settings("notes", {"notes": {"melisma": True}})["melisma"] is True
    assert effective_settings("notes", None)["engine"] == "fcpe"


def test_another_lyrics_source_drops_the_old_sources_text_but_keeps_the_languages():
    own = {"lyrics": {"source": "text", "text": "la", "hyphenated": True, "language2": "it"}, "align": {"engine": "legacy"}}
    assert merge_settings(own, {"lyrics": {"source": "whisper", "model": "fast"}}) == \
        {"lyrics": {"source": "whisper", "model": "fast", "language2": "it"}, "align": {"engine": "legacy"}}
    assert merge_settings(own, {"align": {"engine": None}}).get("align") is None
    assert own["align"] == {"engine": "legacy"}, "the song's settings are not changed in place"


@pytest.mark.parametrize("changes", [
    "legacy", {"alignment": {}}, {"align": "legacy"}, {"align": {"engine": "magic"}}, {"align": {"model": "x"}},
    {"notes": {"melisma": "off"}}, {"notes": {"melisma": 1}}, {"lyrics": {"source": "text"}},
    {"lyrics": {"source": "text", "text": "  "}}, {"tempo": {"bpm": 120}},
    {"lyrics": {"passage_seconds": 1}}, {"lyrics": {"passage_seconds": 31}}, {"lyrics": {"passage_seconds": 8.5}},
    {"lyrics": {"passage_seconds": "8"}}, {"lyrics": {"passage_seconds": True}},
])
def test_unknown_settings_are_refused(changes):
    with pytest.raises(InvalidRetry):
        check_settings(changes)


def test_whisper_passages_are_a_number_of_seconds_and_stay_with_the_model():
    own = merge_settings({}, check_settings({"lyrics": {"source": "whisper", "passage_seconds": 8}}))
    assert merge_settings(own, {"lyrics": {"model": "fast"}}) == \
        {"lyrics": {"source": "whisper", "passage_seconds": 8, "model": "fast"}}
    assert merge_settings(own, {"lyrics": {"passage_seconds": None}}) == {"lyrics": {"source": "whisper"}}
    assert "passage_seconds" not in effective_settings("lyrics", {})


def test_an_unknown_step_is_refused():
    with pytest.raises(InvalidRetry):
        to_rerun("generating")
