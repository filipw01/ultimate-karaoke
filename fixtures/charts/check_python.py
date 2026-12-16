"""Reads every chart here with the engine's Python readers and compares with its .expected.json (see README.md).

    python3 -B fixtures/charts/check_python.py

Only reads; needs nothing but the standard library. A test in creator/backend/tests can call `check_all`.
"""

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "creator" / "backend"))

from services.duet import merge_shared  # noqa: E402
from services.reference_comparison import parse_ultrastar_file  # noqa: E402
from services.song_library import decode_chart, list_charts  # noqa: E402
from services.song_tags import song_tags  # noqa: E402
from services.ultrastar import to_midi_pitches, video_assets_from_headers  # noqa: E402

# (golden, rap, freestyle)
FLAGS = {"normal": (False, False, False), "golden": (True, False, False), "rap": (False, True, False),
         "rapGolden": (True, True, False), "freestyle": (False, False, True)}
KINDS = {flags: kind for kind, flags in FLAGS.items()}


def expected(path: Path, parser: str) -> dict:
    """The expectation for one parser: the shared one with this parser's `differs` put in."""
    data = json.loads(path.read_text(encoding="utf-8"))
    for dotted, value in data.pop("differs", {}).get(parser, {}).items():
        target = data
        *parents, last = dotted.split(".")
        for key in parents:
            target = target[key]
        if value is None:
            target.pop(last, None)
        else:
            target[last] = value
    return data


def trimmed(elements: list) -> list:
    """This reader drops the spaces around a syllable."""
    return [{**el, "syllable": el["syllable"].strip()} if "syllable" in el else el for el in elements]


def read_elements(parsed: dict) -> list:
    """(singer, element) for every note and line break. The reader returns the two in separate lists."""
    out = []
    for note in parsed["notes"]:
        kind = KINDS[(note["is_golden"], note["is_rap"], note["is_freestyle"])]
        out.append((note.get("singer"), {"type": kind, "startBeat": note["start_beat"], "duration": note["duration"],
                                         "pitch": note["pitch"], "syllable": note["syllable"].strip()}))
    for brk in parsed["breaks"]:
        end = {} if brk["beat2"] is None else {"endBeat": brk["beat2"]}
        out.append((brk.get("singer"), {"type": "break", "startBeat": brk["beat1"], **end}))
    return out


def by_beat(elements: list) -> list:
    return sorted(elements, key=lambda el: (el["startBeat"], el["type"] != "break"))


def editor_form(el: dict, singer) -> dict:
    """An element as merge_shared and the editor have it."""
    if el["type"] == "break":
        return {**el, "singer": singer}
    golden, rap, freestyle = FLAGS[el["type"]]
    return {**{key: value for key, value in el.items() if key != "type"},
            "isGolden": golden, "isRap": rap, "isFreestyle": freestyle, "singer": singer}


def check(chart: Path, library: dict) -> list:
    """What this chart is read as differently than expected."""
    want = expected(chart.with_suffix(".expected.json"), "python")
    content = decode_chart(chart.read_bytes()).replace("\r\n", "\n").replace("\r", "\n")   # as main.py _prepare_chart
    parsed = parse_ultrastar_file(content)
    headers, read, problems = parsed["headers"], want["read"], []

    def same(what, got, wanted):
        if got != wanted:
            problems.append(f"{chart.name}: {what}: got {got!r}, expected {wanted!r}")

    same("headers", headers, want["headers"])
    same("bpm", parsed["bpm"], read.get("bpm"))
    same("gapMs", parsed["gap"], read.get("gapMs"))
    same("audioFile", headers.get("AUDIO") or headers.get("MP3"), read.get("audioFile"))   # as chart_media
    video = video_assets_from_headers(headers)
    same("videoFile", video.get("video_filename"), read.get("videoFile"))
    same("youtubeId", video.get("youtube_url", "").rpartition("=")[2] or None, read.get("youtubeId"))
    same("videoGapSec", video.get("video_gap"), read.get("videoGapSec"))
    same("tags", song_tags(content), {"tags": read.get("tags", []), "draft": read.get("draft", False)})
    same("midiShift", 60 if to_midi_pitches(content)[1] else 0, want["midiShift"])
    row = library.get(chart.name) or {}
    for column in ("artist", "title", "creator", "language", "genre", "edition"):
        same(f"library {column}", row.get(column), read.get(column, ""))

    got = read_elements(parsed)
    for track in want["tracks"]:
        singer = track["singer"]
        mine = [el for s, el in got if s == singer or (singer and s == "both")]
        same(f"track {singer}", by_beat(mine), by_beat(trimmed(track["elements"])))
    if want["tracks"][0]["singer"] is None:
        same("singers", parsed["duet"], None)
    else:
        same("singers", parsed["duet"], read.get("singers", {"p1": "Singer 1", "p2": "Singer 2"}))
        same("merged", merge_shared([editor_form(el, singer) for singer, el in got]),
             [editor_form(el, el["singer"]) for el in trimmed(want["merged"])])
    return problems


def check_all() -> list:
    library = {row["chart"]: row for row in list_charts(str(HERE))}
    return [problem for chart in sorted(HERE.glob("*.txt")) for problem in check(chart, library)]


if __name__ == "__main__":
    found = check_all()
    print("\n".join(found) or f"{len(list(HERE.glob('*.txt')))} charts are read as expected")
    sys.exit(bool(found))
