"""From aligned syllables to the chart's notes: the steps after the lyrics timing, the same for the whole song
(Generate) and for a range of it (the editor's "AI generate notes" on a loop, /api/segment-generate).

0. held notes: a syllable lasts while the voice keeps singing it (the aligner ends long-held vowels early),
   services/note_holds.py,
1. melisma: long syllables whose pitch moves become several notes ("gas ~ ~"), services/melisma.py,
2. GAME's sung note per syllable (FCPE's median where it finds none), services/game_notes.py,
3. the final pitch per note (octave check, repeated lines) decided on the whole syllables and frozen,
4. consonant trimming (forced alignment only), services/consonant_trim.py.

Each step can be turned off, for one song with `build_notes`' parameters, for all with the environment variables that are
their defaults (ULTRASTAR_HOLD_NOTES, ULTRASTAR_MELISMA, ULTRASTAR_NOTE_ENGINE, ULTRASTAR_TRIM_CONSONANTS). A failing GAME
leaves FCPE's pitch.
"""

import time
from typing import Callable, List, Optional, Tuple

from utils.logger import log_step


def build_notes(vocal_path: str, syllable_timings: List[dict], pitch_data: dict, language: str, models_dir: str,
                align_engine: str = "ctc", check_cancelled: Optional[Callable[[], None]] = None,
                tag: str = "GENERATE",
                on_progress: Optional[Callable[[int, int], None]] = None, *,
                hold_notes: Optional[bool] = None, split_melisma: Optional[bool] = None,
                note_engine: Optional[str] = None, trim_consonants: Optional[bool] = None) -> Tuple[List[dict], dict]:
    """The timings as notes (one entry per note, each with its frozen "pitch"; None for rap) and what was done:
    {"held_notes", "melisma_notes", "game_found", "trimmed"}. `note_engine`: "game" or "fcpe"."""
    from services import consonant_trim, game_notes, melisma, note_holds
    from services.pitch_detection import freeze_pitches
    hold_notes = note_holds.enabled() if hold_notes is None else hold_notes
    split_melisma = melisma.enabled() if split_melisma is None else split_melisma
    trim_consonants = consonant_trim.enabled() if trim_consonants is None else trim_consonants
    use_game = None if note_engine is None else note_engine != "fcpe"
    info = {"held_notes": 0, "melisma_notes": 0, "game_found": 0, "trimmed": False}
    if not syllable_timings:
        return syllable_timings, info
    loudness = None
    if align_engine == "ctc" and (hold_notes or trim_consonants):
        from services.forced_alignment import frame_loudness
        loudness = frame_loudness(vocal_path)

    if hold_notes and align_engine == "ctc":
        syllable_timings = note_holds.extend_holds(syllable_timings, pitch_data, loudness)
        info["held_notes"] = sum(1 for t in syllable_timings if "held_from" in t)
        log_step(tag, f"Held notes: {info['held_notes']} extended")

    if split_melisma:
        count = len(syllable_timings)
        syllable_timings = melisma.split_melismas(syllable_timings, pitch_data)
        info["melisma_notes"] = len(syllable_timings) - count
        log_step(tag, f"Melisma: {info['melisma_notes']} extra notes")

    if check_cancelled:
        check_cancelled()
    try:
        started = time.time()
        info["game_found"] = game_notes.apply(models_dir, vocal_path, syllable_timings, language, on_progress, use_game)
        log_step(tag, f"Notes (GAME): {info['game_found']}/{len(syllable_timings)} syllables in {time.time() - started:.0f}s")
    except Exception as e:  # the model can't run: FCPE's pitch stays
        log_step(tag, f"Notes (GAME) skipped: {type(e).__name__}: {e}")

    # The pitch is decided on the whole syllables before trimming (shorter notes made it slightly worse).
    syllable_timings = freeze_pitches(pitch_data, syllable_timings)
    if trim_consonants and align_engine == "ctc":
        syllable_timings = consonant_trim.trim(syllable_timings, pitch_data, loudness)
        info["trimmed"] = True
        log_step(tag, "Consonant trimming applied")
    return syllable_timings, info
