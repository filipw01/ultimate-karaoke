"""The lyrics of a chart in the app's lyric format. The odd spellings are from real charts."""

import pytest

from services.alignment_whisper import parse_lyrics
from services.chart_lyrics import chart_lyrics


def chart(*notes, headers="#BPM:300\n"):
    """Notes as the text after the pitch, one beat apart; "-" alone as a line break, others as they are written."""
    lines = []
    for beat, note in enumerate(notes):
        lines.append(f"- {beat}" if note == "BREAK" else note if note[:1] in "P" and note[1:].isdigit()
                     else f"{note[0]} {beat} 1 0 {note[2:]}" if note[:2] in ("R|", "G|", "F|", "*|") else f": {beat} 1 0 {note}")
    return headers + "\n".join(lines) + "\nE\n"


@pytest.mark.parametrize("notes, lyrics", [
    (("Hel", "lo ", "you ", "BREAK", "Bye "), "Hel-lo you\nBye"),                  # a space after the word
    (("Hel", "lo", " you", "BREAK", "Bye"), "Hel-lo you\nBye"),                    # before the word
    (("BREAK", "One", "BREAK", "BREAK", "Two"), "One\nTwo"),
    (("*|Gold", "en ", "F|free "), "Gold-en free"),
    (("Love", "~", "~ ", "me "), "Love me"),                                       # held notes
    (("Love", " ~", " me"), "Love me"),
    (("Love", "~, ", "me", "~!"), "Love, me!"),                                    # … with the punctuation on them
    (("wo", "~n ", "it"), "won it"),                                               # … or the word's last consonant
    (("la", "- ", "la "), "la la"),                                                # a held note written as "-"
    (("sing", "", "ing "), "sing-ing"),
    (("ev - ", "er - ", "y ", "day"), "ev-er-y day"),                              # "the word goes on"
    (("na-", "na-", "na "), "na-na-na"),
    (("oh- ", "yeah"), "oh yeah"),
    (("uh-huh ", "-a", "way"), "uh‿huh a-way"),
    (("ro", "ses", " …", " blue"), "ro-ses … blue"),
    (("(", "hey ", "you)"), "(hey you)"),
    (("w no", "cy ", "z to", "bą"), "w‿no-cy z‿to-bą"),                            # two words on one note
    (("ma", "rzyc-w ", "W-glo", "wie "), "ma-rzyc‿w W‿glo-wie"),
    (("sto ~", "p "), "sto-p"),
    (("sung ", "BREAK", "R|spo", "G|ken ", "BREAK", "sung "), "sung\n[RAP]\nspo-ken\n[/RAP]\nsung"),
    (("BREAK", "~", "BREAK"), ""),
])
def test_a_chart_as_lyrics(notes, lyrics):
    assert chart_lyrics(chart(*notes)) == lyrics


def test_the_tie_keeps_two_words_on_one_note():
    (line,) = parse_lyrics("w‿no-cy z to-bą")
    assert [s["text"] for s in line] == ["w no", "cy ", "z ", "to", "bą "]


def test_a_duet_has_the_lines_of_both_singers_once_in_the_order_they_are_sung():
    first = ": 0 2 0 I \n: 2 2 0 sing \n- 5\n: 20 2 0 to\n: 22 2 0 geth\n: 24 2 0 er\n"
    second = ": 10 2 0 You \n: 12 2 0 sing \n- 15\n: 20 2 0 to\n: 22 2 0 geth\n: 24 2 0 er\n"
    assert chart_lyrics(f"#BPM:300\nP1\n{first}P2\n{second}E\n") == "I sing\nYou sing\nto-geth-er"


def test_windows_line_ends_and_old_rap_prefixes():
    assert chart_lyrics("#BPM:300\r\nF: 0 1 0 yo \r\nF: 1 1 0 man\r\nE\r\n: 9 9 9 after the end\r\n") == "[RAP]\nyo man\n[/RAP]"
