"""Whether somebody else's chart fits this recording, and by how much its GAP has to move.

A chart from USDB is timed to the audio its author had. Another release starts a little earlier or later; a live
version, a remix or a radio edit is another recording. So a few lines are aligned to the vocals (with the aligner of the
app's own charts, services/forced_alignment.py) in three places: the first words say where the singing starts, some in
the middle and near the end whether the rest follows. The chart fits when all three ask for the same shift.

Only the parts of the song with these lines go through the model. `fit` takes anything with `part(start, end)`
(forced_alignment.Listener), so the tests do without one.
"""

from dataclasses import dataclass
from typing import List, Optional

import numpy as np

from services.forced_alignment import (LOW_CONFIDENCE_SCORE, AlignmentError, Word, build_targets, forced_align, romanize,
                                       with_star_column, word_timings)
from utils.logger import log_step

PLACES = (0.0, 0.45, 0.8)   # of the song's lines
PLACE_SYLLABLES = 10        # lines are added to a place until it has this many syllables ...
PLACE_SEC = 20.0            # ... or is this long
MIN_SYLLABLES = 5
TRIES = 3                   # a place that can't be heard (ad-libs, a choir) is tried again some lines on

NEAR_SEC = 8.0              # the first words are looked for this far around the chart's time ...
FAR_SEC = 60.0              # ... and, when they aren't there, this far: a video with an intro
FOLLOW_SEC = 3.0            # the later places: around where the first one puts them

SAME_SEC = 0.2              # a syllable is where the chart has it
MIN_AGREE = 0.6             # of a place's syllables
SPREAD_SEC = 0.25           # between the places
KEEP_SEC = 0.06             # less than this the aligner can't tell: the author's timing stays


@dataclass
class Line:
    starts: List[float]     # of the syllables, by the chart
    letters: List[str]      # the aligner's letters of each
    end: float


def sung_lines(parsed: dict, language: str = "en") -> List[Line]:
    """The lines of a parsed chart (reference_comparison.parse_ultrastar_file), without held notes."""
    gap, beat = parsed["gap"] / 1000.0, 15.0 / parsed["bpm"]
    breaks = sorted(each["beat1"] for each in parsed["breaks"])
    lines, current, passed = [], None, 0
    for note in sorted(parsed["notes"], key=lambda note: note["start_beat"]):
        while passed < len(breaks) and breaks[passed] <= note["start_beat"]:
            passed, current = passed + 1, None
        text = note["syllable"].strip()
        letters = "" if text.startswith("~") else romanize(text.strip("-~ "), language)
        if not letters:
            continue
        if current is None:
            current = Line([], [], 0.0)
            lines.append(current)
        current.starts.append(gap + note["start_beat"] * beat)
        current.letters.append(letters)
        current.end = gap + (note["start_beat"] + note["duration"]) * beat
    return lines


def _place(lines: List[Line], first: int) -> List[Line]:
    chosen = []
    for line in lines[first:]:
        if chosen and (sum(len(each.starts) for each in chosen) >= PLACE_SYLLABLES
                       or line.end - chosen[0].starts[0] > PLACE_SEC):
            break
        chosen.append(line)
    return chosen


def _shift(listener, lines: List[Line], around: float, reach: float) -> Optional[float]:
    """How much later than in the chart these lines are sung, looked for `reach` seconds around `around`. None when they
    aren't heard there in the chart's rhythm."""
    words = [Word("", [], line.letters, index, False) for index, line in enumerate(lines)]
    log_probs, offset = listener.part(lines[0].starts[0] + around - reach, lines[-1].end + around + reach)
    if not len(log_probs):
        return None
    log_probs = with_star_column(log_probs)
    targets, owners = build_targets(words)
    try:
        path = forced_align(log_probs, targets)
    except AlignmentError:   # more letters than there is audio
        return None
    shifts, heard = [], []
    for line, timing in zip(lines, word_timings(path, log_probs, targets, owners, words, offset)):
        letter = 0
        for start, letters in zip(line.starts, line.letters):
            shifts.append(timing.letters[letter][0] - start)
            heard.append(timing.score >= LOW_CONFIDENCE_SCORE)
            letter += len(letters)
    if len(shifts) < MIN_SYLLABLES:
        return None
    middle = float(np.median(shifts))
    agree = [ok and abs(shift - middle) <= SAME_SEC for shift, ok in zip(shifts, heard)]
    return float(np.median([s for s, ok in zip(shifts, agree) if ok])) if np.mean(agree) >= MIN_AGREE else None


def fit(parsed: dict, listener, language: str = "en") -> Optional[int]:
    """By how many milliseconds the chart's GAP has to move to fit the recording (0: it fits as it is), or None when it is
    a chart of another recording, or nobody can tell."""
    try:
        lines = sung_lines(parsed, language)
    except AlignmentError as error:   # a script the aligner can't read
        log_step("USDB", f"The chart can't be checked: {error}")
        return None
    shifts: List[float] = []
    first = 0
    for place in PLACES:
        first = max(first, int(place * len(lines)))
        shift, tried = None, False
        for _ in range(TRIES):
            chosen = _place(lines, first)
            if not chosen:
                break
            tried, first = True, first + len(chosen)
            looked = [(shifts[0], FOLLOW_SEC)] if shifts else [(0.0, NEAR_SEC), (0.0, FAR_SEC)]
            for around, reach in looked:
                shift = _shift(listener, chosen, around, reach)
                if shift is not None:
                    break
            if shift is not None:
                shifts.append(shift)
                break
        if tried and shift is None:
            log_step("USDB", f"The chart's lines aren't heard at {place:.0%} of the song")
            return None
    said = ", ".join(f"{shift:+.2f}" for shift in shifts)
    if len(shifts) < 2 or max(shifts) - min(shifts) > SPREAD_SEC:
        log_step("USDB", f"The chart is of another recording, or too short to tell: {said} s")
        return None
    log_step("USDB", f"The chart fits: {said} s")
    shift = float(np.median(shifts))
    return round(shift * 1000) if abs(shift) >= KEEP_SEC else 0
