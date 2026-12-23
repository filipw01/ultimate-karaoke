# Architecture Overview

> **Status:** Current · **Last updated:** 2026-12-16

## Components

The app (`apps/desktop`, Tauri) starts the engine (`backend/main.py`, Python 3.12 with FastAPI), stops it, gives it a port and
a data folder, and writes its log (`crates/uk-engine`). The page speaks to it only over HTTP, through
`packages/engine-client`; it doesn't know that the engine is written in Python. The steps are modules in `backend/services/`
(onnxruntime, librosa, WhisperX, Demucs, pyphen, uroman, mido), one for each stage, see [pipeline.md](pipeline.md).

See [ADR 0001](../decisions/0001-keep-python-sidecar.md) for why the engine stays in Python.

## Backend modules

| Module | Responsibility |
|---|---|
| `services/processing_queue.py` | The queue's worker: one song at a time, retry from a step, pause |
| `services/pipeline_steps.py` | The steps, their settings, and what runs again when one changes |
| `services/step_records.py` | What each step ran with and left behind, for reuse and for the queue's list |
| `services/generation_steps.py` | Tempo, pitch, alignment, notes and writing as functions |
| `services/vocal_separation.py` | Demucs v4 (`htdemucs`, two stems): vocals + instrumental |
| `services/hyphenation.py` | Syllable splitting of lyrics with pyphen |
| `services/bpm_detection.py` | BPM (essentia if available, else librosa), beat phase, BPM refinement from syllable times |
| `services/pitch_detection.py` | Pitch track (FCPE, PYIN fallback) and the pitch of each syllable |
| `services/forced_alignment.py` | Forced alignment of the lyrics (Tune Studio aligner, uroman) |
| `services/syllable_alignment.py` | Chooses the alignment engine, with fallbacks |
| `services/lyrics_search.py` | Lyrics from LRCLIB |
| `services/melisma.py` | Splits long syllables into `~` notes where the pitch moves |
| `services/youtube.py` | YouTube links: video details and audio download through yt-dlp |
| `services/youtube_preview.py` | Plays a YouTube result before it is chosen: relays a small video file to the player, with ranges |
| `services/download_tools.py` | Downloads and updates yt-dlp and QuickJS on first use |
| `services/alignment_whisper.py` | Syllable timing from WhisperX word/char timestamps (current primary aligner) |
| `services/alignment.py` | Energy-based fallback aligner |
| `services/onset_snapping.py` | Moves syllable starts to nearby spectral onsets |
| `services/ultrastar.py` | Writes the UltraStar `.txt` and the processing summary |
| `services/midi_export.py` | MIDI export of the notes |
| `services/reference_comparison.py` | Compares output with a verified reference `.txt` (timing metrics) |
| `services/audio_cleanup.py` | Mutes cleanup sections in the vocal track |
| `services/backup_service.py` | Session backups |
| `utils/` | Logging, error types and handlers |

## Data storage

Everything is in the data folder (`--data-dir`; the app gives `creator/` in its own): `sessions/`, `uploads/`, `downloads/`,
and `models/` with the aligner, FCPE, GAME and RoFormer. Whisper, Demucs and the word models are in the shared caches,
`~/.cache/huggingface/hub` and `~/.cache/torch/hub/checkpoints`. Without `--data-dir` the data is beside the code, which is
only for development.

## Session lifecycle

1. **Upload** (Step 1): an audio file or a YouTube link's audio is normalised and stored; optionally Demucs
   separates the vocals.
2. **Lyrics** (Step 2): WhisperX transcribes the vocals as a suggestion; the user corrects and hyphenates. Whisper
   word/char timestamps are stored in the session (`whisper_words`, `whisper_chars`).
3. **Generate** (Step 3): BPM → pitch → alignment → `.txt` / MIDI / summary, stored in `session["result"]`. The
   chart is a draft (`#TAGS:Draft`) until the user marks it done ([Song tags and drafts](../features/song-tags.md)).
   A song from the processing queue is written to the Songs folder at this point.
4. **Edit** (final step): the editor saves notes and metadata to the session. If a Songs folder is configured,
   the sidecar writes a game-ready song folder and prepares the video in the background.

Sessions are JSON files in `sessions/` and are loaded at backend start.
