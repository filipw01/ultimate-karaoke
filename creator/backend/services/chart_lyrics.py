"""The lyrics of an existing chart in the app's lyric format (alignment_whisper.py `parse_lyrics`), so a library song can
be generated again with the words and syllables its chart has.

- A line break of the chart ends a line. Nothing is joined or split.
- A note is a syllable: `-` between the notes of a word, a space where the chart has one, before or after the word.
- Held notes (`~`, or a lone `-`) aren't syllables: the notes step finds them again. Punctuation or a last consonant
  written on one (`~,`, `~n`) goes to the syllable before.
- `ev - ` and `na-` mean that the word goes on.
- Two words on one note ("w no|cy", "W-glo|wie") stay one note: `w‿no-cy`. A `-` inside a note becomes a space so.
- A line of mostly rap notes is marked `[RAP]`. Golden and freestyle notes are plain ones.
- A duet gives the lines of both singers in the order they begin, those sung together once.
"""

import re
from typing import List

from services.alignment_whisper import TIE
from services.duet import track_marker

_NOTE = re.compile(r"^(F:|R:|[:*RGF])\s+(-?\d+)\s+(\d+)\s+(-?\d+)(?:\s(.*))?$")


def _sung(text: str) -> bool:
    return bool(re.search(r"[\w&]", text))


class _Line:
    def __init__(self, start: int):
        self.start, self.rap, self.notes = start, 0, 0
        self.words: List[List[str]] = []
        self.open = False   # the next syllable belongs to the last word

    def add(self, text: str, rap: bool) -> None:
        goes_on = re.search(r"\s-\s*$", text)                 # "ev - "
        begins, ends = text[:1].isspace(), text[-1:].isspace() and not goes_on
        text = re.sub(r"\s*-+\s*$", "", text).strip()
        held = text.startswith("~") or not text
        text = re.sub(r"\s*~\s*", "", text).lstrip("-") if "~" in text else text.lstrip("-")
        text = TIE.join(re.split(r"[\s-]+", text))
        if begins and not held:
            self.open = False
        if text:
            last = self.words[-1] if self.words else None
            if last and (held or (self.open or not _sung(text)) and not (_sung(last[-1]) and _sung(text))):
                last[-1] += text if held or self.open else " " + text
            elif last and self.open:
                last.append(text)
            else:
                self.words.append([text])
            if not held:
                self.notes += 1
                self.rap += rap
        self.open = bool(self.words) and not ends

    def text(self) -> str:
        return " ".join("-".join(word) for word in self.words)


def chart_lyrics(content: str) -> str:
    lines: List[_Line] = []
    line, duet = None, False
    for raw in content.replace("\r\n", "\n").replace("\r", "\n").split("\n"):
        note = _NOTE.match(raw)
        if note:
            kind, beat, _, _, text = note.groups()
            if line is None:
                line = _Line(int(beat))
                lines.append(line)
            line.add(text or "", kind in ("R", "G", "F:", "R:"))
        elif raw.startswith("-"):
            line = None
        elif track_marker(raw) is not None:
            line, duet = None, True
        elif raw.strip() == "E":
            break
    out, seen = [], set()
    rap = False
    for line in sorted(lines, key=lambda each: each.start) if duet else lines:
        text = line.text()
        if not _sung(text) or duet and (line.start, text) in seen:
            continue
        seen.add((line.start, text))
        if rap != (line.rap * 2 > line.notes):
            rap = not rap
            out.append("[RAP]" if rap else "[/RAP]")
        out.append(text)
    return "\n".join(out + ["[/RAP]"] * rap)
