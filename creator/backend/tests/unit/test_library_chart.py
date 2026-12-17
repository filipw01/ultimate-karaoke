"""The text of a library chart after a save: only what changed in the app is different."""

import pytest

from services.library_chart import removed_tags, update_chart

CHART = ("#TITLE:Żółw\r\n#ARTIST:Łąka\r\n#MP3:a.mp3\r\n#BPM:300\r\n#GAP:10\r\n"
         ": 0 1 5 żó\r\n: 2 1 5 łw \r\n: 4 1 5 idzie\r\nE\r\n")


def app(text, *changes):
    """The chart as the app has it: one kind of line end, MIDI pitches."""
    text = text.lstrip("﻿").replace("\r\n", "\n").replace("\r", "\n").replace(" 1 5 ", " 1 65 ")
    for old, new in changes:
        assert old in text
        text = text.replace(old, new)
    return text


@pytest.mark.parametrize("encoding", ["utf-8", "utf-8-sig", "cp1250", "utf-16", "utf-16-le"])
@pytest.mark.parametrize("line_end", ["\r\n", "\n", "\r"])
def test_the_bytes_of_the_file_stay(encoding, line_end):
    from services.song_library import decode_chart
    data = CHART.replace("\r\n", line_end).encode(encoding)
    content = app(decode_chart(data))   # cp1250 is read as cp1252: wrong letters on screen, the right ones in the file
    assert update_chart(data, content, {}) == data
    changed = update_chart(data, content.replace("4 1 65", "4 1 66"), {})
    before, after = data.decode(encoding).split(line_end), changed.decode(encoding).split(line_end)
    assert [(a, b) for a, b in zip(before, after) if a != b] == [(": 4 1 5 idzie", ": 4 1 6 idzie")]
    assert len(before) == len(after)


def test_a_letter_the_encoding_of_the_file_does_not_have():
    data = "#TITLE:é\n#ENCODING:CP1252\n#BPM:300\n: 0 1 5 a\nE\n".encode("cp1252")
    changed = update_chart(data, app(data.decode("cp1252"), (" a\n", " ł\n")), {})
    assert changed.decode("utf-8-sig") == "#TITLE:é\n#ENCODING:UTF8\n#BPM:300\n: 0 1 5 ł\nE\n"


def test_pitches_stay_the_way_the_file_has_them():
    data = b"#TITLE:T\n#BPM:300\n: 0 1 65 a\n: 2 1 65 b\nE\n"
    assert update_chart(data, data.decode().replace("2 1 65", "2 1 64"), {}) == data.replace(b"2 1 65", b"2 1 64")


@pytest.mark.parametrize("notes", [
    ": 0 1 65 See \n: 2 1 65 them \n: 4 1 65 stone\n",
    ": 0 1 65 Saw \n: 2 1 65 the \n: 4 1 65 stone\n",
    ": 0 1 65 See\n: 2 1 65 the \n: 4 1 65 stone\n",
    ": 0 1 65 See \n: 2 1 65 the\n: 4 1 65 stone\n",
    ": 0 1 65 See \n: 2 1 65 then\n: 4 1 65 stone\n",
    ": 0 1 65 See \n: 2 1 65 the \n- 3\n: 4 1 65 stone\n",
    ": 0 1 65 See \n: 4 1 65 stone\n",
])
@pytest.mark.parametrize("spaces", [("", " ", " "), (" ", " ", "")])
def test_words_end_where_the_app_says(notes, spaces):
    """The space may be written at the end of one note or at the start of the next, but there is one between two words."""
    def words(text):
        lines = [line for line in text.splitlines() if line[0] in ":-"]
        return "".join("\n" if line[0] == "-" else line.split(" ", 4)[4] for line in lines)
    at_end = spaces[0]
    data = (f"#BPM:300\n: 0 1 5 See{at_end}\n: 2 1 5 {'' if at_end else ' '}the{at_end}\n"
            f": 4 1 5 {'' if at_end else ' '}stone\nE\n").encode()
    out = words(update_chart(data, "#BPM:300\n" + notes + "E\n", {}).decode())
    assert [line.strip() for line in out.split("\n")] == [line.strip() for line in words(notes).split("\n")]


def test_tags_are_set_removed_and_added_in_place():
    data = b"#TITLE:T\n#COVER:a.jpg\n#BPM:300\n#OWN:x\n: 0 1 5 a\nE\n"
    out = update_chart(data, app(data.decode()), {"COVER": None, "VIDEO": "v.mp4"})
    assert out == b"#TITLE:T\n#BPM:300\n#OWN:x\n#VIDEO:v.mp4\n: 0 1 5 a\nE\n"


def test_a_new_tempo_drops_medley_beats_only_when_the_app_did_not_keep_them():
    data = b"#TITLE:T\n#BPM:300\n#MEDLEYSTARTBEAT:4\n: 0 1 5 a\nE\n"
    assert b"MEDLEY" in update_chart(data, app(data.decode(), ("300", "150")), {})
    assert b"MEDLEY" not in update_chart(data, "#TITLE:T\n#BPM:150\n: 0 1 65 a\nE\n", {})
    assert b"MEDLEY" in update_chart(data, "#TITLE:T\n#BPM:300\n: 0 1 65 a\nE\n", {})


def test_tags_only_the_editor_knows_do_not_reach_the_file():
    data = b"#TITLE:T\n#BPM:300\n: 0 1 5 a\nE\n"
    assert update_chart(data, "#TITLE:T\n#BPM:300\n#METRONOMEANCHOR:3\n#LANGUAGE:English\n: 0 1 65 a\nE\n", {}) == data


def test_removed_tags_are_those_a_user_could_remove():
    before = "#FIXER:a\n#COMMENT:b\n#START:-0,4\n#END:900\n#MEDLEYSTARTBEAT:3\n: 0 1 5 a\nE"
    assert removed_tags(before, "#FIXER:a\n: 0 1 5 a\nE") == ["COMMENT", "END", "MEDLEYSTARTBEAT"]
    assert removed_tags(before, "#FIXER:a\nP1\n: 0 1 5 a\nE") == ["COMMENT", "END"]
    assert removed_tags("", "#COMMENT:again\nE", ["COMMENT", "END"]) == ["END"]


def test_a_solo_made_of_a_duet_has_no_singers():
    data = b"#TITLE:T\n#BPM:300\n#P1:A\n#P2:B\nP1\n: 0 1 5 a\nP2\n: 2 1 5 b\nE\n"
    assert update_chart(data, "#TITLE:T\n#BPM:300\n: 0 1 65 a\n: 2 1 65 b\nE\n", {}) == (
        b"#TITLE:T\n#BPM:300\n: 0 1 5 a\n: 2 1 5 b\nE\n")
