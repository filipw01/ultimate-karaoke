"""The steps from vocals and lyrics to a chart, in the order they run: tempo, pitch, align, notes, write.

Each is a function of its inputs, so a step can be run again without those before it. Nothing here knows about sessions:
`main.py` gives them their inputs and keeps what they return. What each step does is described in
docs/architecture/pipeline.md.

Services are imported when a step runs, so the server starts without loading them.
"""

import os
import uuid
from typing import Callable, List, Optional

from services.song_tags import carry_tags
from utils.logger import log_step

Progress = Callable[[int, int], None]


def tempo(vocal_path: str, original_path: Optional[str]) -> dict:
    """{"bpm", "audio_duration", "beat_phase_sec", "heard"}: the song's tempo, where its beats fall in the audio, and what
    each beat tracker said."""
    log_step("GENERATE", "Step 1/4: BPM detection")
    from services.bpm_detection import detect_beat_phase, detect_bpm, get_audio_duration
    heard: List[float] = []
    bpm = detect_bpm(vocal_path, original_audio_path=original_path, heard=heard)
    audio_duration = get_audio_duration(vocal_path)
    return {"bpm": bpm, "audio_duration": audio_duration,
            "beat_phase_sec": detect_beat_phase(original_path or vocal_path, bpm), "heard": heard}


def pitch(vocal_path: str, engine: Optional[str] = None) -> dict:
    """The pitch track of the vocals (services/pitch_detection.py)."""
    log_step("GENERATE", "Step 2/4: Pitch detection")
    from services.pitch_detection import detect_pitches
    return detect_pitches(vocal_path, engine)


def align(vocal_path: str, lyrics: str, language: str, pitch_data: dict, bpm: float, *,
          whisper_words: list, whisper_chars: list, whisper_method: str = "whisper",
          cache_dir: Optional[str] = None, on_progress: Optional[Progress] = None,
          engine: Optional[str] = None, get_whisper: Optional[Callable[[], tuple]] = None) -> dict:
    """{"timings", "engine", "gap_ms", "bpm"}: when each syllable is sung, and the GAP and chart BPM that follow.

    Forced alignment of the user's lyrics, falling back to WhisperX matching, then energy. See
    services/syllable_alignment.py, also for `engine` and `get_whisper`. The "engine" returned is the one that worked.
    """
    log_step("GENERATE", "Step 3/4: Syllable alignment")
    from services.syllable_alignment import align_syllables
    timings, used = align_syllables(
        vocal_path, lyrics, language,
        pitch_data=pitch_data,
        whisper_words=whisper_words,
        whisper_chars=whisper_chars,
        get_whisper=get_whisper,
        engine=engine,
        cache_dir=cache_dir,
        on_progress=on_progress,
    )
    log_step("GENERATE", f"Alignment ({used}, whisper={whisper_method}): {len(timings)} syllables")

    # Onset snapping refines WhisperX boundaries; forced alignment snaps to the voice itself.
    if used == "legacy" and timings:
        try:
            from services.onset_snapping import snap_to_onsets
            timings = snap_to_onsets(vocal_path, timings)
            log_step("GENERATE", "Onset snapping applied")
        except Exception as e:
            log_step("GENERATE", f"Onset snapping skipped: {e}")

    # GAP = time of first vocal note, so beat 0 = first sung syllable.
    gap_ms = 0
    if timings:
        first_start_ms = timings[0]["start"] * 1000
        gap_ms = max(0, int(round(first_start_ms)))
        log_step("GENERATE", f"GAP: {gap_ms}ms (first syllable at {first_start_ms:.0f}ms → beat 0)")

    # Refine BPM using syllable timestamps (can recover exact BPM), then a fine grid (~600: doubled for slow songs) so
    # notes can start and end where they are sung.
    from services.bpm_detection import chart_bpm, refine_bpm
    bpm = chart_bpm(refine_bpm(timings, gap_ms, bpm))
    log_step("GENERATE", f"Chart BPM: {bpm}")
    assign_lines(timings, lyrics)
    return {"timings": timings, "engine": used, "gap_ms": gap_ms, "bpm": bpm}


def assign_lines(timings: List[dict], lyrics: str) -> None:
    """Give each syllable the number of the lyrics line it is in."""
    from services.alignment_whisper import parse_lyrics
    lines = [line_number for line_number, line in enumerate(parse_lyrics(lyrics)) for _ in line]
    for timing, line_number in zip(timings, lines):
        timing["line_index"] = line_number


def notes(vocal_path: str, timings: List[dict], pitch_data: dict, language: str, models_dir: str, align_engine: str, *,
          check_cancelled: Optional[Callable[[], None]] = None, on_progress: Optional[Progress] = None,
          settings: Optional[dict] = None) -> dict:
    """{"timings", "game_found"}: the syllables as notes with their final pitches. Melisma, GAME's notes and consonant
    trimming are the same steps as for a range of the song (segment_generate), see services/note_pipeline.py. `settings`:
    the step's in services/pipeline_steps.py."""
    settings = settings or {}
    from services.note_pipeline import build_notes
    timings, info = build_notes(vocal_path, timings, pitch_data, language, models_dir, align_engine, check_cancelled,
                                on_progress=on_progress, hold_notes=settings.get("hold_notes"),
                                split_melisma=settings.get("melisma"), note_engine=settings.get("engine"),
                                trim_consonants=settings.get("trim_consonants"))
    return {"timings": timings, "game_found": info["game_found"]}


def pitch_label(pitch_data: dict, game_found: int, count: int) -> str:
    """The engine that actually ran (FCPE, or PYIN as fallback) and how many syllables GAME decided."""
    label = pitch_data.get("method", "PYIN")
    return f"{label} + GAME notes ({game_found}/{count} syllables)" if game_found else label


def alignment_label(timings: List[dict]) -> str:
    """The alignment that was actually used, from the timings themselves."""
    if not timings:
        return "Energy-based fallback"
    methods = set(t.get("method", "unknown") for t in timings)
    if "ctc" in methods:
        low = sum(1 for t in timings if t.get("low_confidence"))
        return f"Forced alignment (Tune Studio aligner, {len(timings)} syllables, {low} to check)"
    if "whisperx" in methods:
        matched = sum(1 for t in timings if t.get("method") == "whisperx")
        by_char = sum(1 for t in timings if t.get("split_method") == "char")
        return f"WhisperX ({matched}/{len(timings)} syllables, {by_char} char-split)"
    if "whisper" in methods:
        matched = sum(1 for t in timings if t.get("method") == "whisper")
        return f"Whisper ({matched}/{len(timings)} syllables)"
    if "fallback_energy" in methods:
        return "Energy-based fallback"
    if "fallback_even" in methods:
        return "Even distribution fallback"
    return f"Mixed ({', '.join(methods)})"


def write(timings: List[dict], pitch_data: dict, *, bpm: float, gap_ms: int, audio_duration: float, game_found: int,
          artist: str, title: str, language: str, language2: Optional[str], original_path: Optional[str],
          previous_chart: Optional[str], downloads_dir: str, name: str) -> dict:
    """Write the chart, the MIDI and the summary into `downloads_dir`, their names made unique from `name`.

    Returns {"txt_file", "midi_file", "summary_file", "ultrastar_content", "pitch_method", "alignment_method"}.
    `previous_chart` is the chart this one replaces: the song keeps its tags.
    """
    log_step("GENERATE", "Step 4/4: Generating output files")
    from services.midi_export import generate_midi
    from services.ultrastar import generate_processing_summary, generate_ultrastar
    audio_ext = os.path.splitext(original_path or "")[1] or ".mp3"
    content = generate_ultrastar(
        syllable_timings=timings,
        pitch_data=pitch_data,
        bpm=bpm,
        gap_ms=gap_ms,
        artist=artist,
        title=title,
        language=language,
        mp3_filename=f"{artist} - {title}{audio_ext}",
        language2=language2,
    )
    # A generated chart is a draft until the user marks it done (docs/features/song-tags.md)
    content = carry_tags(content, previous_chart, draft=True)
    pitch_method = pitch_label(pitch_data, game_found, len(timings))
    alignment_method = alignment_label(timings)
    summary = generate_processing_summary(
        syllable_timings=timings,
        bpm=bpm,
        gap_ms=gap_ms,
        audio_duration=audio_duration,
        pitch_method=pitch_method,
        alignment_method=alignment_method,
    )

    # A queued song can finish while another session is being edited or generated.
    artifact_id = f"{name}_{uuid.uuid4().hex[:8]}"
    files = {"txt_file": f"song_{artifact_id}.txt", "midi_file": f"pitches_{artifact_id}.mid",
             "summary_file": f"summary_{artifact_id}.txt"}
    with open(os.path.join(downloads_dir, files["txt_file"]), "w", encoding="utf-8", newline="\r\n") as f:
        f.write(content)
    generate_midi(timings, pitch_data, bpm, os.path.join(downloads_dir, files["midi_file"]))
    with open(os.path.join(downloads_dir, files["summary_file"]), "w", encoding="utf-8") as f:
        f.write(summary)
    return {**files, "ultrastar_content": content, "pitch_method": pitch_method, "alignment_method": alignment_method}
