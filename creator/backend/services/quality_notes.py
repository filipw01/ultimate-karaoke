"""What the engine knows about how sure a finished draft is, as numbers and line numbers: the `quality` of the write
step's record. It is read from what the steps left behind and changes nothing in the chart; which numbers make a song
worth a look is for the app to decide (docs/architecture/pipeline.md, "Quality notes").

Lines are counted from 1, as the chart has them: empty lines and [RAP] markers of the lyrics don't count.
"""

import math
from statistics import median
from typing import List, Optional

import numpy as np

# 662 finished charts (40,000 lines): 99 % of the lines have up to 13 syllables, the longest 23.
LONG_LINE = 24
LONG_LINE_FACTOR = 3        # times the song's median, when that is more than …
LONG_LINE_AT_LEAST = 16     # … this
GUESSED = 0.6
BREATH_SEC = 1.0            # a pause up to this long doesn't end a stretch of singing
EDGE_SEC = 0.15             # singing this close to a note belongs to it


def quality_notes(timings: List[dict], pitch_data: dict, tempo: dict, chart_bpm: float, game_found: int) -> dict:
    """`timings` as written into the chart, `tempo` the tempo step's output."""
    syllables = [t for t in timings if not str(t.get("syllable", "")).strip().startswith("~")]
    lines: dict = {}
    for timing in syllables:
        lines.setdefault(timing.get("line_index", 0), []).append(timing)
    methods: dict = {}
    for timing in syllables:
        method = timing.get("method") or "unknown"
        methods[method] = methods.get(method, 0) + 1
    low = sum(1 for t in syllables if _is_unsure(t))
    return {
        "syllables": len(syllables), "notes": len(timings), "game_notes": game_found,
        "methods": {method: _share(count, len(syllables)) for method, count in sorted(methods.items())},
        "low_confidence": {"syllables": low, "share": _share(low, len(syllables)),
                           "lines": [_unsure(number, line) for number, line in sorted(lines.items())
                                     if any(_is_unsure(t) for t in line)]},
        "lines": _lengths(lines),
        "voice": _voice(timings, pitch_data),
        "tempo": _tempo(tempo, chart_bpm),
    }


def _is_unsure(timing: dict) -> bool:
    """The aligner's own verdict; WhisperX and the fallbacks have none, but a word they didn't hear has its place guessed,
    with a confidence of at most 0.55 (0.68 and more when heard: services/alignment_whisper.py)."""
    own = timing.get("low_confidence")
    return bool(own) if own is not None else float(timing.get("confidence") or 0) < GUESSED


def _share(part: float, whole: float) -> float:
    return round(part / whole, 3) if whole else 0.0


def _at(number: int, line: List[dict]) -> dict:
    return {"line": number + 1, "start_ms": round(line[0]["start"] * 1000), "syllables": len(line)}


def _unsure(number: int, line: List[dict]) -> dict:
    return {**_at(number, line), "low": sum(1 for t in line if _is_unsure(t)),
            "confidence": round(min(float(t.get("confidence") or 0) for t in line), 3)}


def _lengths(lines: dict) -> dict:
    counts = [len(line) for line in lines.values()]
    if not counts:
        return {"count": 0, "median": 0, "longest": 0, "long": []}
    usual = median(counts)
    limit = min(LONG_LINE, max(LONG_LINE_AT_LEAST, LONG_LINE_FACTOR * usual))
    return {"count": len(counts), "median": usual, "longest": max(counts),
            "long": [_at(number, line) for number, line in sorted(lines.items()) if len(line) > limit]}


def _voice(timings: List[dict], pitch_data: dict) -> dict:
    """Singing no note covers (missing words, or a backing voice) and notes where nobody sings."""
    from services.pitch_detection import CONFIDENCE_THRESHOLD
    times = np.asarray(pitch_data["times"], dtype=float)
    sung = (np.asarray(pitch_data["midi_notes"]) > 0) & (np.asarray(pitch_data["confidences"], dtype=float) >= CONFIDENCE_THRESHOLD)
    frame = float(np.median(np.diff(times))) if len(times) > 1 else 0.0
    covered, silent = np.zeros(len(times), bool), 0
    for timing in timings:
        a, b = np.searchsorted(times, [timing["start"], timing["end"]])
        silent += not timing.get("is_rap") and not sung[a:max(b, a + 1)].any()
        a, b = np.searchsorted(times, [timing["start"] - EDGE_SEC, timing["end"] + EDGE_SEC])
        covered[a:b] = True
    alone = times[sung & ~covered]
    gap = None
    if len(alone):
        ends = np.flatnonzero(np.diff(alone) > BREATH_SEC)
        stretches = list(zip(alone[np.r_[0, ends + 1]], alone[np.r_[ends, len(alone) - 1]] + frame))
        start, end = max(stretches, key=lambda s: s[1] - s[0])
        if end - start > BREATH_SEC:
            gap = {"start_ms": round(start * 1000), "end_ms": round(end * 1000)}
    return {"sung_sec": round(float(sung.sum()) * frame, 1), "without_note_sec": round(len(alone) * frame, 1),
            "notes_without_voice": int(silent), "longest_gap": gap}


def _tempo(tempo: dict, chart_bpm: float) -> dict:
    """`heard`: what each beat tracker said. `halved`/`doubled`: how many of them had to be, to come between 80 and 180.
    `chart_factor`: what the song's tempo was multiplied by for a finer grid, `refined` whether the syllables corrected it."""
    detected, heard = tempo["bpm"], tempo.get("heard")
    factor = 2.0 ** round(math.log2(chart_bpm / detected)) if detected > 0 and chart_bpm > 0 else 1.0
    return {"song_bpm": round(detected / 4, 3), "chart_bpm": chart_bpm, "chart_factor": factor,
            "refined": abs(chart_bpm - detected * factor) > 0.01,
            "heard": heard, "halved": _count(heard, lambda bpm: bpm > 180), "doubled": _count(heard, lambda bpm: bpm < 80)}


def _count(heard: Optional[list], test) -> Optional[int]:
    return None if heard is None else sum(1 for bpm in heard if test(bpm))
