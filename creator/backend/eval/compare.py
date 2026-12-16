"""Compare the saved outputs of two runs (eval/recording.py): exactly, or against how much runs differ by themselves.

**Exact** is for a replay: the models gave the same answers, so every byte has to be the same.

**Within the spread** is for a live run. Several runs of the baseline show how far its charts move on their own;
a candidate passes when it is as close to one of them as they are to each other. What never moves (the lyrics'
syllables, the alignment engine, whether the song succeeded) has to be the same.
"""

import json
import os
from itertools import combinations
from typing import Dict, List

BINARY_OUTPUTS = ("chart.txt", "pitches.mid", "summary.txt")
# name → (label, format); each is a distance between two runs of a song, 0 when they are the same
MEASURES = {
    "notes": ("notes ±", "{:.0f}"),
    "onset_mean_ms": ("onset mean ms", "{:.1f}"),
    "onset_max_ms": ("onset max ms", "{:.0f}"),
    "offset_mean_ms": ("offset mean ms", "{:.1f}"),
    "offset_max_ms": ("offset max ms", "{:.0f}"),
    "pitch_changed_pct": ("pitch changed %", "{:.1f}"),
    "bpm": ("BPM ±", "{:.3f}"),
    "gap_ms": ("GAP ± ms", "{:.0f}"),
}
EPSILON = 1e-6


# ── exact ───────────────────────────────────────────────────
def value_differences(a, b, path: str = "") -> List[str]:
    """Where two JSON values differ, as "path: a ≠ b"."""
    if isinstance(a, dict) and isinstance(b, dict):
        out = []
        for key in sorted({*a, *b}):
            where = f"{path}.{key}" if path else str(key)
            if key not in a or key not in b:
                out.append(f"{where}: only in {'the second' if key not in a else 'the first'}")
            else:
                out += value_differences(a[key], b[key], where)
        return out
    if isinstance(a, list) and isinstance(b, list):
        out = [] if len(a) == len(b) else [f"{path}: {len(a)} ≠ {len(b)} entries"]
        for i, (x, y) in enumerate(zip(a, b)):
            out += value_differences(x, y, f"{path}[{i}]")
        return out
    # 1 and 1.0 (or True) are written differently, so they count as different
    return [] if type(a) is type(b) and a == b else [f"{path}: {_short(a)} ≠ {_short(b)}"]


def _short(value) -> str:
    text = repr(value)
    return text if len(text) <= 60 else text[:57] + "…"


def exact_differences(first: str, second: str) -> List[str]:
    """What differs between two songs' output folders, [] when they are byte-identical."""
    out = []
    for name in BINARY_OUTPUTS:
        a, b = os.path.join(first, name), os.path.join(second, name)
        if os.path.isfile(a) != os.path.isfile(b):
            out.append(f"{name}: only in {'the first' if os.path.isfile(a) else 'the second'}")
        elif os.path.isfile(a) and _read(a) != _read(b):
            out.append(f"{name}: differs")
    with open(os.path.join(first, "result.json"), encoding="utf-8") as f, \
         open(os.path.join(second, "result.json"), encoding="utf-8") as g:
        return out + value_differences(json.load(f), json.load(g))


def _read(path: str) -> bytes:
    with open(path, "rb") as f:
        return f.read()


# ── within the spread ───────────────────────────────────────
def load_song(folder: str) -> dict:
    with open(os.path.join(folder, "result.json"), encoding="utf-8") as f:
        return json.load(f)


def syllables(timings: List[dict]) -> List[dict]:
    """The sung syllables of a chart's notes: text, start, end and pitch of the first note. The `~` notes of a melisma
    belong to the syllable before them."""
    out: List[dict] = []
    for note in timings:
        if note["syllable"].strip().startswith("~") and out:
            out[-1]["end"] = note["end"]
        else:
            out.append({"text": note["syllable"].strip(), "start": note["start"], "end": note["end"],
                        "pitch": note.get("pitch")})
    return out


def fixed_properties(song: dict) -> dict:
    """What has to be the same in every run."""
    timings = (song["result"] or {}).get("syllable_timings") or []
    return {"state": song["state"], "engine": "/".join(sorted({t.get("method", "") for t in timings})),
            "syllables": [s["text"] for s in syllables(timings)]}


def distance(a: dict, b: dict) -> Dict[str, float]:
    """How far apart two runs of a song are (MEASURES). Both must have the same syllables."""
    ra, rb = a["result"], b["result"]
    sa, sb = syllables(ra.get("syllable_timings") or []), syllables(rb.get("syllable_timings") or [])
    if len(sa) != len(sb):
        raise ValueError("The runs have different syllables")
    onsets = [abs(x["start"] - y["start"]) * 1000 for x, y in zip(sa, sb)] or [0.0]
    offsets = [abs(x["end"] - y["end"]) * 1000 for x, y in zip(sa, sb)] or [0.0]
    return {
        "notes": abs(len(ra.get("syllable_timings") or []) - len(rb.get("syllable_timings") or [])),
        "onset_mean_ms": sum(onsets) / len(onsets), "onset_max_ms": max(onsets),
        "offset_mean_ms": sum(offsets) / len(offsets), "offset_max_ms": max(offsets),
        "pitch_changed_pct": 100 * sum(x["pitch"] != y["pitch"] for x, y in zip(sa, sb)) / max(1, len(sa)),
        "bpm": abs(ra["bpm"] - rb["bpm"]), "gap_ms": abs(ra["gap_ms"] - rb["gap_ms"]),
    }


def spread(runs: List[dict]) -> dict:
    """How much runs of the same code differ: the largest distance between two of them per measure, and which of the
    fixed properties did not hold even here."""
    if len(runs) < 2:
        raise ValueError("The spread needs at least two runs")
    fixed = [fixed_properties(r) for r in runs]
    unstable = [key for key in fixed[0] if any(f[key] != fixed[0][key] for f in fixed)]
    measurable = not unstable and fixed[0]["state"] == "ready"
    distances = [distance(a, b) for a, b in combinations(runs, 2)] if measurable else []
    return {"unstable": unstable, "state": fixed[0]["state"],
            "measures": {m: max(d[m] for d in distances) for m in MEASURES} if distances else {}}


def compare_to_spread(candidate: dict, runs: List[dict]) -> dict:
    """`candidate` against baseline `runs`: {"problems": [...], "measures": {name: (value, allowed)}}. A measure's value
    is the distance to the nearest baseline run, allowed is the largest distance between two of them."""
    allowed = spread(runs)
    if allowed["unstable"]:
        return {"problems": [f"the baseline itself isn't stable: {', '.join(allowed['unstable'])}"], "measures": {}}
    want, got = fixed_properties(runs[0]), fixed_properties(candidate)
    problems = [f"{key}: {_short(want[key])} → {_short(got[key])}" for key in want if want[key] != got[key]]
    if problems or want["state"] != "ready":
        return {"problems": problems, "measures": {}}
    distances = [distance(candidate, run) for run in runs]
    measures = {m: (min(d[m] for d in distances), allowed["measures"][m]) for m in MEASURES}
    problems = [f"{MEASURES[m][0]}: {value:.3f}, the baseline moves by {limit:.3f}"
                for m, (value, limit) in measures.items() if value > limit + EPSILON]
    return {"problems": problems, "measures": measures}


# ── reports ─────────────────────────────────────────────────
def spread_table(rows: Dict[str, dict]) -> str:
    lines = ["| song | " + " | ".join(label for label, _ in MEASURES.values()) + " |",
             "|" + "---|" * (len(MEASURES) + 1)]
    for song, row in rows.items():
        cells = [fmt.format(row["measures"][m]) for m, (_, fmt) in MEASURES.items()] if row["measures"] else \
            [f"not stable: {', '.join(row['unstable'])}" if row["unstable"] else row["state"]] + ["–"] * (len(MEASURES) - 1)
        lines.append(f"| {song} | " + " | ".join(cells) + " |")
    return "\n".join(lines)


def comparison_table(rows: Dict[str, dict]) -> str:
    lines = ["| song | result | " + " | ".join(label for label, _ in MEASURES.values()) + " |",
             "|" + "---|" * (len(MEASURES) + 2)]
    for song, row in rows.items():
        cells = [f"{fmt.format(row['measures'][m][0])} (≤ {fmt.format(row['measures'][m][1])})"
                 for m, (_, fmt) in MEASURES.items()] if row["measures"] else ["–"] * len(MEASURES)
        lines.append(f"| {song} | {'; '.join(row['problems']) or 'ok'} | " + " | ".join(cells) + " |")
    return "\n".join(lines)
