"""Alignment evaluation on real songs against verified reference charts.

    cd backend
    ../.venv/bin/python -m eval.run_eval                     # all engines, all songs
    ../.venv/bin/python -m eval.run_eval --engines ctc --songs "Beautiful Day"

The lyrics come from the reference chart, so every engine aligns exactly the reference syllables and
errors compare one to one. Expensive steps (vocal separation, Whisper, pitch, emissions) are cached
in eval/cache/, so re-runs after an alignment change take seconds. Writes a Markdown report to
eval/reports/.

Engines:
  legacy        WhisperX words + chars → align_whisper → onset snapping (the app before forced alignment)
  ctc           forced alignment with the singing aligner, silence-gated (the app today)
  ctc-mms       as ctc, with the stock MMS speech aligner
  ctc-voice     as ctc, plus snapping word starts to voiced pitch
  ctc-ungated   as ctc, without the silence gate
  ctc-onsets    as ctc, plus the app's onset snapping

Guarding a code change (docs/development/testing.md, "Record, replay, compare"): the songs through the queue's default
path, from the audio file to the chart. Runs are kept in eval/recordings/<name>/.

    ../.venv/bin/python -m eval.run_eval --record base1            # run live, keep the charts and the models' answers
    ../.venv/bin/python -m eval.run_eval --replay base1            # today's code on those answers: byte-identical?
    ../.venv/bin/python -m eval.run_eval --spread base1 base2 base3                  # how much live runs differ
    ../.venv/bin/python -m eval.run_eval --compare new --baseline base1 base2 base3  # is a live run within that?
"""

import argparse
import glob
import json
import os
import shutil
import sys
import time
from datetime import datetime

import numpy as np
import yaml

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from eval.metrics import big_jumps, melisma_summary, note_parts, pitch_summary, summarize, timing_errors  # noqa: E402
from eval.reference import audio_file, lyrics_text, parse_reference  # noqa: E402

CACHE = os.path.join(HERE, "cache")
REPORTS = os.path.join(HERE, "reports")
RECORDINGS = os.path.join(HERE, "recordings")
ENGINES = ["legacy", "ctc", "ctc-split", "ctc-split-old", "ctc-mms", "ctc-voice", "ctc-ungated", "ctc-onsets"]
SPLITTING = {"ctc-split": "new", "ctc-split-old": "old"}


def slug(name: str) -> str:
    return "".join(c if c.isalnum() else "_" for c in name).strip("_")


def log(message: str) -> None:
    print(f"[eval {datetime.now():%H:%M:%S}] {message}", flush=True)


# ── cached expensive steps ──────────────────────────────────
def vocals_for(song: dict, mix_path: str) -> str:
    if song.get("vocals"):
        return os.path.expanduser(song["vocals"])
    out_dir = os.path.join(CACHE, slug(song["name"]))
    target = os.path.join(out_dir, "vocals.wav")
    if not os.path.isfile(target):
        from services.vocal_separation import separate_vocals
        os.makedirs(out_dir, exist_ok=True)
        log(f"  separating vocals (Demucs) ...")
        vocals, _ = separate_vocals(mix_path, out_dir)
        import soundfile as sf
        data, sr = sf.read(vocals)
        sf.write(target, data, sr)
        if os.path.abspath(vocals) != target:
            os.remove(vocals)
    return target


def whisper_for(song: dict, vocals: str, model_name: str) -> tuple:
    """WhisperX words + chars, exactly as the app's transcription step makes them."""
    path = os.path.join(CACHE, slug(song["name"]), f"whisperx_{model_name}.json")
    if os.path.isfile(path):
        with open(path) as f:
            data = json.load(f)
        return data["words"], data["chars"]
    import whisperx
    log(f"  transcribing with WhisperX {model_name} ...")
    model = whisperx.load_model(model_name, "cpu", compute_type="int8")
    audio = whisperx.load_audio(vocals)
    result = model.transcribe(audio, batch_size=4, language=song.get("language", "en"))
    align_model, metadata = whisperx.load_align_model(language_code=result.get("language", "en"), device="cpu")
    aligned = whisperx.align(result["segments"], align_model, metadata, audio, "cpu", return_char_alignments=True)
    words = [{"word": w.get("word", "").strip(), "start": round(w["start"], 4), "end": round(w["end"], 4),
              "score": round(w.get("score", 0), 4)}
             for w in aligned.get("word_segments", []) if w.get("start") is not None and w.get("end") is not None]
    chars = [{"char": c["char"], "start": round(c["start"], 4), "end": round(c["end"], 4)}
             for seg in aligned.get("segments", []) for c in seg.get("chars", [])
             if c.get("char", "").strip() and c.get("start") is not None and c.get("end") is not None]
    with open(path, "w") as f:
        json.dump({"words": words, "chars": chars, "text": [s["text"] for s in result["segments"]]}, f)
    return words, chars


PITCH_ENGINE = os.environ.get("EVAL_PITCH", "fcpe")  # as the app (services/pitch_detection.py)


def pitch_for(song: dict, vocals: str, engine: str = None) -> dict:
    engine = engine or PITCH_ENGINE
    path = os.path.join(CACHE, slug(song["name"]), "pitch.npz" if engine == "pyin" else f"pitch_{engine}.npz")
    if os.path.isfile(path):
        data = np.load(path)
        return {k: data[k] for k in data.files}
    from services.pitch_detection import detect_pitches_fcpe, detect_pitches_pyin
    log(f"  pitch ({engine}) ...")
    pitch = detect_pitches_fcpe(vocals) if engine == "fcpe" else detect_pitches_pyin(vocals)
    np.savez(path, **{k: v for k, v in pitch.items() if isinstance(v, np.ndarray)})
    return pitch


# ── engines ─────────────────────────────────────────────────
def run_engine(engine: str, song: dict, lyrics: str, vocals: str, whisper_model: str) -> list:
    if engine == "legacy":
        from services.alignment_whisper import align_whisper
        from services.onset_snapping import snap_to_onsets
        words, chars = whisper_for(song, vocals, whisper_model)
        results = align_whisper(lyrics, words, song.get("language", "en"), char_timestamps=chars, audio_path=vocals)
        return snap_to_onsets(vocals, results)

    from services.forced_alignment import align_lyrics_to_emissions, compute_emissions, frame_loudness
    cache = os.path.join(CACHE, slug(song["name"]))
    emissions = compute_emissions(vocals, cache_dir=cache, model_name="mms" if engine == "ctc-mms" else "sung")
    loudness = frame_loudness(vocals)
    language = song.get("language", "en")
    if engine in ("ctc", "ctc-mms", "ctc-split", "ctc-split-old"):
        return align_lyrics_to_emissions(lyrics, emissions, snap_voice=False, loudness_db=loudness, language=language)
    if engine == "ctc-voice":
        return align_lyrics_to_emissions(lyrics, emissions, pitch_data=pitch_for(song, vocals), loudness_db=loudness)
    if engine == "ctc-ungated":
        return align_lyrics_to_emissions(lyrics, emissions, snap_voice=False)
    if engine == "ctc-onsets":
        from services.onset_snapping import snap_to_onsets
        return snap_to_onsets(vocals, align_lyrics_to_emissions(lyrics, emissions, snap_voice=False,
                                                                loudness_db=loudness))
    raise ValueError(f"Unknown engine {engine}")


def split_notes(engine: str, results: list, pitch: dict) -> list:
    """The notes the writer gets: syllables, split into melisma parts for the split engines."""
    if SPLITTING.get(engine) == "new":
        from services.melisma import split_melismas
        return split_melismas(results, pitch)
    if SPLITTING.get(engine) == "old":
        from services.pitch_detection import get_pitch_subsegments
        out = []
        for r in results:
            parts = [] if r.get("is_rap") else get_pitch_subsegments(pitch, r["start"], r["end"])
            if len(parts) < 2:
                out.append(r)
                continue
            for k, part in enumerate(parts):
                text = r["syllable"].rstrip(" ") if k == 0 else ("~ " if k == len(parts) - 1 and r["syllable"].endswith(" ") else "~")
                out.append({**r, "start": part["start"], "end": part["end"], "pitch": int(part["pitch"]), "syllable": text})
        return out
    return results


def pitch_for_results(song: dict, vocals: str, results: list, ref, engine: str = "ctc") -> dict:
    """Our pitch per note (as the writer picks it) against the chart's, and the note splitting."""
    from services.pitch_detection import syllable_pitch, syllable_pitches
    pitch = pitch_for(song, vocals)
    notes = split_notes(engine, results, pitch)
    final = syllable_pitches(pitch, notes)  # as the writer picks them
    groups = note_parts(notes, final)
    first = [parts[0][2] for parts in groups]  # each syllable's first note, as the chart's syllable pitch
    raw = [syllable_pitch(pitch, r["start"], r["end"]) for r in results]
    summary = pitch_summary(first, [p == 0 for p in raw], [s.pitch for s in ref], [s.sung for s in ref])
    summary["big_jumps"] = big_jumps(final, [n["line_index"] for n in notes])
    summary.update(melisma_summary(groups, ref))
    return summary


# ── report ──────────────────────────────────────────────────
COLUMNS = [("median_ms", "median ms", "{:.0f}"), ("median_ms_unbiased", "median ms (no bias)", "{:.0f}"),
           ("within_100ms", "≤100 ms %", "{:.0f}"), ("within_250ms", "≤250 ms %", "{:.0f}"),
           ("gross", "gross >500 ms", "{}"), ("gross_pct", "gross %", "{:.1f}"), ("bias_ms", "bias ms", "{:+.0f}"),
           ("pitch_class_pct", "pitch class %", "{:.0f}"), ("within_1_pct", "pitch ±1 %", "{:.0f}"),
           ("unvoiced_pct", "no pitch %", "{:.0f}"), ("octave_err_pct", "octave err %", "{:.1f}"),
           ("big_jumps", "jumps >8ve", "{}"), ("split_f1", "split F1", "{:.0f}"),
           ("frame_pitch_pct", "frame pitch %", "{:.0f}"), ("frame_pitch_1_pct", "frame ±1 %", "{:.0f}")]


def table(rows: list) -> str:
    head = "| song | engine | syllables | " + " | ".join(c[1] for c in COLUMNS) + " | time s |"
    sep = "|" + "---|" * (len(COLUMNS) + 4)
    lines = [head, sep]
    for row in rows:
        if "error" in row:
            lines.append(f"| {row['song']} | {row['engine']} | – | " + " | ".join("–" for _ in COLUMNS) + f" | {row['error']} |")
            continue
        s = row["summary"]
        lines.append(f"| {row['song']} | {row['engine']} | {s['syllables']} | "
                     + " | ".join(fmt.format(s[key]) for key, _, fmt in COLUMNS) + f" | {row['seconds']:.1f} |")
    return "\n".join(lines)


def worst(results: list, ref, errors: np.ndarray, count: int = 8) -> str:
    order = np.argsort(-np.abs(errors))[:count]
    lines = ["| # | syllable | line | reference s | aligned s | error ms |", "|---|---|---|---|---|---|"]
    for i in sorted(order):
        lines.append(f"| {i} | {ref[i].text} | {ref[i].line + 1} | {ref[i].start:.2f} | {results[i]['start']:.2f} | {errors[i] * 1000:+.0f} |")
    return "\n".join(lines)


def chart_and_audio(song: dict) -> tuple:
    """A song's reference chart (text) and the audio file it names."""
    folder = os.path.expanduser(song["folder"])
    txt = os.path.join(folder, song["txt"]) if song.get("txt") else glob.glob(os.path.join(glob.escape(folder), "*.txt"))[0]
    with open(txt, encoding="utf-8", errors="replace") as f:
        content = f.read()
    return content, os.path.join(folder, audio_file(content))


# ── record, replay, compare (eval/recording.py, eval/compare.py) ─
def run_folder(name: str) -> str:
    return os.path.join(RECORDINGS, name)


def run_songs(songs: list, name: str, recording: bool, models_dir: str, retries: tuple = ()) -> int:
    """Record the songs as run `name`, or replay them and compare with what was recorded. A replay also retries each
    finished song from the steps `retries`: what is reused must lead to the same chart."""
    from eval.compare import exact_differences
    from eval.recording import engine_for_runs, run_song
    main_module, data = engine_for_runs(models_dir)
    failed = []
    try:
        if recording:
            from services.game_notes import is_downloaded
            if not is_downloaded(main_module.MODELS_DIR):
                print(f"GAME isn't in {main_module.MODELS_DIR} (--models-dir): the charts would be made without it.")
                return 1
        for song in songs:
            folder = os.path.join(run_folder(name), slug(song["name"]))
            if not recording and not os.path.isfile(os.path.join(folder, "models", "calls.json")):
                failed.append(song["name"])
                log(f"{song['name']}: not in the recording")
                continue
            out = folder if recording else os.path.join(data, "replay", slug(song["name"]))
            started = time.time()
            problems = run_song(main_module, song, chart_and_audio(song)[1], out, os.path.join(folder, "models"), recording,
                                retries)
            if recording:
                with open(os.path.join(out, "result.json"), encoding="utf-8") as f:
                    result = json.load(f)
                log(f"{song['name']}: {result['state']} {result['error'] or ''} in {time.time() - started:.0f}s")
                continue
            problems += exact_differences(folder, out)
            for step in retries:
                problems += [f"from {step}: {problem}" for problem in exact_differences(folder, os.path.join(out, step))]
            log(f"{song['name']}: " + (f"{len(problems)} DIFFERENCES" if problems else "identical")
                + f" ({time.time() - started:.0f}s)")
            for problem in problems[:20]:
                print(f"    {problem}", flush=True)
            if problems:
                failed.append(song["name"])
    finally:
        shutil.rmtree(data, ignore_errors=True)
    if not recording:
        print(f"\nReplay of {name}: {len(songs) - len(failed)} of {len(songs)} songs byte-identical")
    return 1 if failed else 0


def compare_runs(songs: list, baseline: list, candidate: str = None) -> int:
    """The spread of the `baseline` runs, or whether the run `candidate` is within it. Writes a report."""
    from eval.compare import compare_to_spread, comparison_table, load_song, spread, spread_table
    rows = {}
    for song in songs:
        folders = [os.path.join(run_folder(name), slug(song["name"])) for name in [*baseline, *([candidate] if candidate else [])]]
        missing = [f for f in folders if not os.path.isfile(os.path.join(f, "result.json"))]
        if missing:
            log(f"{song['name']}: skipped, not in {', '.join(os.path.relpath(f, RECORDINGS) for f in missing)}")
            continue
        runs = [load_song(f) for f in folders]
        rows[song["name"]] = compare_to_spread(runs[-1], runs[:-1]) if candidate else spread(runs)
    bad = [name for name, row in rows.items() if row.get("problems")]
    what = f"{candidate} against {', '.join(baseline)}" if candidate else f"Spread of {', '.join(baseline)}"
    explanation = ("Distance to the nearest baseline run, in brackets the largest distance between two of them."
                   if candidate else "The largest distance between two of these runs of the same code.")
    table_text = comparison_table(rows) if candidate else spread_table(rows)
    verdict = f"{len(rows) - len(bad)} of {len(rows)} songs within the spread" if candidate else f"{len(rows)} songs"
    os.makedirs(REPORTS, exist_ok=True)
    path = os.path.join(REPORTS, f"{'compare' if candidate else 'spread'}_{datetime.now():%Y%m%d_%H%M%S}.md")
    with open(path, "w") as f:
        f.write(f"# {what}\n\n{explanation}\n\n{table_text}\n\n{verdict}\n")
    print(table_text)
    print(f"\n{what}: {verdict}\nreport: {path}")
    return 1 if bad or not rows else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--songs-file", default=os.path.join(HERE, "songs.yaml"))
    parser.add_argument("--songs", nargs="*", help="only these song names")
    parser.add_argument("--engines", nargs="*", default=ENGINES, choices=ENGINES)
    parser.add_argument("--whisper-model", default="medium", help="model for the legacy engine (app default: medium)")
    guard = parser.add_argument_group("record, replay, compare")
    mode = guard.add_mutually_exclusive_group()
    mode.add_argument("--record", metavar="RUN", help="run the songs live through the queue and keep everything as RUN")
    mode.add_argument("--replay", metavar="RUN", help="run the code on RUN's recorded model answers; must be identical")
    mode.add_argument("--spread", metavar="RUN", nargs="+", help="how much these live runs differ")
    mode.add_argument("--compare", metavar="RUN", help="is this live run within the spread of --baseline?")
    guard.add_argument("--retry-from", metavar="STEP", nargs="+", default=[],
                       help="with --replay: also retry each song from these steps (tempo pitch align notes write)")
    guard.add_argument("--baseline", metavar="RUN", nargs="+", default=[], help="the live runs --compare measures against")
    guard.add_argument("--models-dir", default=os.path.join(os.path.dirname(HERE), "models"),
                       help="where GAME is installed (default: the development data folder)")
    args = parser.parse_args()
    if (args.spread and len(args.spread) < 2) or (args.compare and len(args.baseline) < 2):
        parser.error("the spread needs at least two live runs")

    if not os.path.isfile(args.songs_file):
        print(f"No {args.songs_file}: copy eval/songs.example.yaml to eval/songs.yaml and edit it.")
        return 1
    with open(args.songs_file) as f:
        songs = yaml.safe_load(f)["songs"]
    if args.songs:
        songs = [s for s in songs if s["name"] in args.songs]
    if args.record or args.replay:
        return run_songs(songs, args.record or args.replay, bool(args.record), args.models_dir,
                         () if args.record else tuple(args.retry_from))
    if args.spread or args.compare:
        return compare_runs(songs, args.spread or args.baseline, args.compare)

    rows, details = [], []
    for song in songs:
        content, audio_path = chart_and_audio(song)
        ref = parse_reference(content)
        lyrics = lyrics_text(ref)
        log(f"{song['name']}: {len(ref)} syllables")
        vocals = vocals_for(song, audio_path)
        details.append(f"## {song['name']}\n")
        for engine in args.engines:
            started = time.time()
            try:
                results = run_engine(engine, song, lyrics, vocals, args.whisper_model)
                errors = timing_errors(results, [s.start for s in ref])
            except Exception as error:  # report and continue with the next engine
                log(f"  {engine}: FAILED {type(error).__name__}: {error}")
                rows.append({"song": song["name"], "engine": engine, "error": f"{type(error).__name__}: {error}"})
                continue
            summary = summarize(errors)
            summary.update(pitch_for_results(song, vocals, results, ref, engine))
            rows.append({"song": song["name"], "engine": engine, "summary": summary, "seconds": time.time() - started})
            log(f"  {engine}: median {summary['median_ms']:.0f} ms, gross {summary['gross']} "
                f"({summary['gross_pct']:.1f} %), bias {summary['bias_ms']:+.0f} ms | pitch class "
                f"{summary['pitch_class_pct']:.0f} %, ±1 {summary['within_1_pct']:.0f} %, unvoiced {summary['unvoiced_pct']:.0f} %, "
                f"octave errors {summary['octave_err_pct']:.1f} %, jumps >octave {summary['big_jumps']} | splits "
                f"{summary['splits_ours']}/{summary['splits_chart']} P {summary['split_precision']:.0f} R "
                f"{summary['split_recall']:.0f} F1 {summary['split_f1']:.0f} | frame pitch {summary['frame_pitch_pct']:.0f} % "
                f"±1 {summary['frame_pitch_1_pct']:.0f} %")
            details.append(f"### {engine}: worst syllables\n\n{worst(results, ref, errors)}\n")

    os.makedirs(REPORTS, exist_ok=True)
    path = os.path.join(REPORTS, f"eval_{datetime.now():%Y%m%d_%H%M%S}.md")
    totals = []
    for engine in args.engines:
        ok = [r for r in rows if r["engine"] == engine and "summary" in r]
        if ok:
            syllables = sum(r["summary"]["syllables"] for r in ok)
            gross = sum(r["summary"]["gross"] for r in ok)
            totals.append(f"| {engine} | {len(ok)} | {syllables} | {gross} | {gross / syllables * 100:.1f} | "
                          f"{np.median([r['summary']['median_ms'] for r in ok]):.0f} |")
    report = "\n".join([
        f"# Alignment evaluation {datetime.now():%Y-%m-%d %H:%M}",
        "",
        "Start-time error per syllable against the reference chart. **gross** = off by more than 500 ms "
        "(the misplaced notes). **bias** = median signed error (a constant offset of the chart or engine).",
        "",
        "## Totals",
        "",
        "| engine | songs | syllables | gross | gross % | median of song medians ms |",
        "|---|---|---|---|---|---|",
        *totals,
        "",
        "## Per song",
        "",
        table(rows),
        "",
        *details,
    ])
    with open(path, "w") as f:
        f.write(report)
    log(f"report: {path}")
    print("\n" + table(rows))
    return 0


if __name__ == "__main__":
    sys.exit(main())
