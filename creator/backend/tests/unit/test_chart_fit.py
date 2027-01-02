"""Whether a chart from USDB fits the recording, with a listener that hears exactly what a test sings to it."""

import numpy as np
import pytest

from services.chart_fit import fit, sung_lines
from services.forced_alignment import BLANK, FRAME_SEC, NUM_CLASSES, VOCAB, romanize
from services.reference_comparison import parse_ultrastar_file

WORDS = ("morn ing light is fall ing down / on the riv er by the town / ev ery win dow shines like gold / "
         "sto ries that were nev er told / walk with me a lit tle while / count the sec onds and the miles / "
         "when the night comes back a gain / we will dance be neath the rain / call my name a cross the bay / "
         "I was nev er far a way").split(" / ")
LINE_SEC = 9.0


def sung(words=WORDS, first=12.0, step=0.4):
    """[(syllable, start)] per line; the rhythm is uneven, as in a song."""
    return [[(syllable, first + k * LINE_SEC + i * step + (i % 3) * 0.07) for i, syllable in enumerate(line.split())]
            for k, line in enumerate(words)]


def chart(lines, gap=12000, bpm=300.0):
    beat = 15.0 / bpm
    text = [f"#TITLE:Song\n#ARTIST:Singer\n#BPM:{bpm}\n#GAP:{gap}"]
    for line in lines:
        beats = [round((start - gap / 1000) / beat) for _, start in line]
        text += [f": {at} 4 60 {syllable}" for at, (syllable, _) in zip(beats, line)] + [f"- {beats[-1] + 10}"]
    return parse_ultrastar_file("\n".join(text + ["E"]))


class Heard:
    """Letters at their times, silence elsewhere."""

    def __init__(self, lines, seconds=170.0):
        self.parts = []
        self.log_probs = np.full((int(seconds / FRAME_SEC), NUM_CLASSES), -9.0, np.float32)
        self.log_probs[:, BLANK] = -0.01
        for syllable, start in (each for line in lines for each in line):
            for i, letter in enumerate(romanize(syllable)):
                frame = round((start + i * 0.06) / FRAME_SEC)
                if 0 <= frame < len(self.log_probs):
                    self.log_probs[frame, [BLANK, VOCAB[letter]]] = -5.0, -0.05

    def part(self, start, end):
        first = max(0, int(start / FRAME_SEC))
        self.parts.append((start, end))
        return self.log_probs[first:max(first, int(end / FRAME_SEC))], first * FRAME_SEC


def moved(lines, by):
    return [[(syllable, start + by) for syllable, start in line] for line in lines]


@pytest.mark.parametrize("late", [0.0, 0.03, -0.7, 1.4, 8.0, 41.0])
def test_the_first_words_say_how_far_the_gap_has_to_move(late):
    shift = fit(chart(sung()), Heard(moved(sung(), late)))
    assert shift == 0 if abs(late) < 0.06 else shift == pytest.approx(late * 1000, abs=45)


def test_only_some_of_the_song_is_listened_to():
    heard = Heard(sung())
    assert fit(chart(sung()), heard) == 0
    assert len(heard.parts) == 3 and sum(end - start for start, end in heard.parts) < 85


def test_a_version_with_a_part_cut_out_does_not_fit():
    assert fit(chart(sung()), Heard(sung()[:4] + moved(sung()[4:], -20))) is None
    assert fit(chart(sung()), Heard(sung()[:7] + moved(sung()[7:], 1.5))) is None


def test_another_tempo_does_not_fit():
    faster = [[(syllable, start * 0.97) for syllable, start in line] for line in sung()]
    assert fit(chart(sung()), Heard(faster)) is None


def test_other_words_or_none_do_not_fit():
    other = sung([" ".join(reversed(line.split())) for line in reversed(WORDS)])
    assert fit(chart(sung()), Heard(other)) is None
    assert fit(chart(sung()), Heard([])) is None


def test_a_place_nobody_can_hear_is_tried_some_lines_on():
    lines = sung()
    assert fit(chart(lines), Heard(moved(lines[2:], 0.5))) == pytest.approx(500, abs=45)


def test_held_notes_are_not_listened_for():
    parsed = parse_ultrastar_file("#BPM:300\n#GAP:1000\n: 0 4 60 Hel\n: 4 4 60 lo\n: 8 4 62 ~\n- 20\n: 24 4 60 you\nE")
    assert [(line.letters, line.starts) for line in sung_lines(parsed)] == [(["hel", "lo"], [1.0, 1.2]), (["you"], [2.2])]
