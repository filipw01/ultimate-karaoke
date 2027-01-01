# AI Pipeline

> **Status:** Current · **Last updated:** 2026-12-16

How audio and lyrics become an UltraStar `.txt`, as implemented today. The planned change of the alignment stage is
described in [plans/forced-alignment.md](../plans/forced-alignment.md).

## Overview

```
song.mp3 ──► Demucs ──► vocals.wav ──┬─► WhisperX ASR ─► lyric suggestion ─► user edits + hyphenation ─┐
                                     │        └─► wav2vec2 align ─► whisper_words (fallback only)       │
                                     ├─► BPM + beat phase                                               ▼
                                     ├─► PYIN pitch ─────────────►  syllable alignment ◄───── final lyrics
                                     └─► aligner emissions ──────►  (forced alignment)
                                                                               │
                                                     GAP, BPM refinement, notes ─► .txt  .mid  summary
```

## Default profile

What "the default configuration" means: a song added to the processing queue, with no environment variable and no
setting of its own. Changing any of it is a decision with an evaluation of its own, never a side effect
(see "Record, replay, compare" in [testing.md](../development/testing.md)).

| Step | Default | Falls back to | Switch for the whole process |
|---|---|---|---|
| Separation | Demucs 4.0.1 `htdemucs`, two stems | – | – |
| Chart | USDB's, when one fits the recording ([USDB lookup](../features/usdb-lookup.md)); the steps below are skipped then | own notes | – |
| Lyrics | LRCLIB, by artist, title and length | the song waits for the user | – |
| Hyphenation | pyphen with the sung-syllable rules | a generic vowel rule | – |
| Tempo | librosa (essentia only when installed; it isn't in the pinned environment) | – | – |
| Pitch track | FCPE | PYIN | `ULTRASTAR_PITCH_ENGINE` |
| Alignment | `ctc`: forced alignment with the Tune Studio aligner | `legacy` (WhisperX matching), then `energy` | `ULTRASTAR_ALIGNMENT_ENGINE` |
| Held notes | on | – | `ULTRASTAR_HOLD_NOTES` |
| Melisma (`~` notes) | on | – | `ULTRASTAR_MELISMA` |
| Note pitches | GAME 1.0.3 | FCPE's median | `ULTRASTAR_NOTE_ENGINE` |
| Consonant trimming | on | – | `ULTRASTAR_TRIM_CONSONANTS` |
| Chart BPM | doubled or halved towards 600 | – | – |

In the queue nobody has transcribed the song, so `legacy` has no word times to work with when it is only a fallback;
a song that *asks* for `legacy` (below) is transcribed first. An alignment a song asks for has no fallback: when it
doesn't work, the step fails and the chart stays as it was. The exact package versions are in
`backend/requirements-lock/`, the model files with revision, size and SHA-256 in `backend/requirements-lock/models.json`.

## Steps, and retry from a step

The queue takes a song through eight steps (`services/pipeline_steps.py`); tempo to write are the functions of
`services/generation_steps.py`, which `main.py` `_generate` calls in this order:

```
download → separate → lyrics → tempo → pitch → align → notes → write
```

| Step | Works on | Its settings | What it leaves |
|---|---|---|---|
| `download` | – | `url` | the mix |
| `separate` | the mix | `engine`: `demucs`, `roformer` | the stems |
| `lyrics` | – (the stems for Whisper) | `source`: `usdb` (default: USDB's chart, else LRCLIB), `lrclib`, `text`, `whisper`, `youtube`, `chart`; `text`, `hyphenated`; `model`, `passage_seconds`, `word_times` (Whisper); `language`, `language2` | the hyphenated lyrics |
| `tempo` | mix and stems | – | in the record |
| `pitch` | stems | `engine`: `fcpe`, `pyin` | `pitch.npz` |
| `align` | stems, lyrics, tempo | `engine`: `ctc`, `legacy`, `energy` | `align.json` |
| `notes` | stems, pitch, alignment | `engine`: `game`, `fcpe`; `melisma`, `hold_notes`, `trim_consonants` | `notes.json` |
| `write` | all of them | – | chart, MIDI, summary |

**Records.** `session["steps"]` has one record per step: state, settings, duration, error, the last log lines of a
failure, a hash of its output and a fingerprint of its settings and inputs (`services/step_records.py`). Large outputs are
files in `sessions/<id>/steps/`; they go when the project is deleted. A step whose fingerprint is unchanged is reused,
so a restart, a pause or a retry goes on where the song stopped. **Generate** in the app (`POST /api/generate/{id}`)
reuses nothing: every step runs with the defaults, as before.

**What runs again** (`to_rerun`): the step asked for, every step whose settings change, and what works on their output.
Two rules follow from the table rather than from the order: another pitch engine leaves the alignment alone (it doesn't
use the pitch track), and a new separation keeps the lyrics unless they came from Whisper. Lyrics the user typed or
corrected are only replaced when the retry is about the lyrics.
A file uploaded after a step failed is that step's output: a mix (`POST /api/upload-mix/{id}`) for the download, vocals
for the separation. The step only runs again when the retry names it. With `keep_names=true` another mix doesn't rename
the song.

**Whisper's lines.** Each passage Whisper hears becomes a line of the lyrics. WhisperX joins up to 30 s of singing into a
passage, which gives lines of many words; a song in two languages uses 8 s. `passage_seconds` (2 to 30) sets it for a
song; 8 gives about a line or two. Shorter passages take longer and Whisper hears other words in them, not only other
lines. Naming a `source` in a retry starts over, so send `model` and `passage_seconds` along with it.

**Lyrics from the chart.** `"source": "chart"` takes the words and syllables of the chart the song has now, without
LRCLIB and without hyphenation (`services/chart_lyrics.py`): for a library song whose words were corrected in the chart.

- A line break of the chart is a line break of the lyrics. Every note with text is one syllable, spaces are where the
  chart has them.
- Held notes (`~`, or a lone `-`) are left out, and the notes step finds them again. Punctuation or a last consonant
  written on one goes to the syllable before it.
- Two words on one note stay on one note: "w no|cy" becomes `w‿no-cy`. The tie works in pasted lyrics too. A hyphen
  inside a note becomes a space ("W-glo|wie" → "W glo|wie").
- Lines of rap notes stay rap. Golden and freestyle notes become plain ones, and a duet becomes a solo chart with the
  lines of both singers, as with any regeneration.

**The song's chart is safe.** The old one stays until the new one is written, and is kept in **Backups** then. A chart
marked done (no `Draft` tag) is only regenerated with `replace_done`. The new one is a draft again. A retry that fails
leaves the old chart in place and the song under "Needs attention".

### Quality notes

After `write`, the step's record and its row in the queue have `quality`: what the engine knows about how sure the draft
is (`services/quality_notes.py`). Numbers and line numbers only; the chart doesn't change, and what counts as "needs a
look" is for the app. Lines count from 1 as in the chart: empty lines and `[RAP]` markers of the lyrics don't count.

| Field | Says |
|---|---|
| `syllables`, `notes`, `game_notes` | sung syllables; notes with the held ones (`~`); notes whose pitch came from GAME |
| `methods` | share of the syllables per alignment method (`ctc`, `whisperx`, `fallback_energy`, …) |
| `low_confidence` | `syllables`, `share`, and `lines` with one the aligner was unsure about: `line`, `start_ms`, `syllables`, `low`, `confidence` (the lowest) |
| `lines` | `count`, `median` and `longest` in syllables, `long`: lines far longer than the rest (over three times the median and over 16 syllables) or than any line anyone sings (over 24) |
| `voice` | `sung_sec`; `without_note_sec`, singing that no note covers, and the `longest_gap` of it; `notes_without_voice`, notes where nobody sings |
| `tempo` | `song_bpm`, `chart_bpm`; `chart_factor`, what the song's tempo was multiplied by for a finer grid (the chart plays the same); `refined`, whether the syllables corrected it; `heard`, what each beat tracker said, `halved` and `doubled` how many of them had to be to come between 80 and 180 |

The limit of 24 syllables comes from 662 finished charts: 99 % of their 40,000 lines have up to 13, the longest 23.

What the unsure lines are worth, on the twelve golden songs (577 lines, five live runs of each; 47 lines had a syllable
that moved by more than 250 ms between the runs):

| Lines marked | How many | Of them moved | Of the moved ones found |
|---|---|---|---|
| with any unsure syllable | 194 | 23 % | 94 % |
| with a quarter of them unsure | 89 | 40 % | 77 % |
| with 40 % of them unsure | 42 | 62 % | 55 % |

Rap has an unsure syllable in nearly every line and hardly moves. A line that doesn't move can still be wrong, the same way
in every run.

### The queue's API

Changing requests need the app's own origin. Steps and settings that don't exist give 400, a song being processed or a
chart marked done 409.

| Request | Does |
|---|---|
| `GET /api/processing-queue` | `{items, paused}`; each item has `steps`: `step`, `state` (`waiting`, `running`, `done`, `failed`, `skipped`: USDB's chart made it unnecessary), `settings`, `seconds`, `reused`, `error`, `log`. `library_chart` is the path of the chart a library song came from, `autosave_error` why the finished song couldn't be written to the songs folder; both `null` otherwise. `lyrics_match` names the song LRCLIB's lyrics are filed under next to the one asked for: `{asked: {artist, title}, found: {artist, title, album, duration, id}, same_artist, same_title}` (case, accents and punctuation don't count); `null` for other lyrics. `GET /api/lyrics-search/{id}` has the same as `match`. `downloads` is only there when the song waits for something to be downloaded ([Asking first](ai-models.md#asking-first)) |
| `POST /api/processing-queue/{id}/retry` | Queues the song again. Returns `{rerun, reused, settings}` |
| `POST /api/processing-queue/retry` | The same for `ids`. Returns `{queued, refused}`; one refused song doesn't stop the others |
| `POST /api/processing-queue/pause`, `/resume` | Stops after the running step; goes on. A restart of the app ends a pause |
| `DELETE /api/processing-queue/{id}` | Takes a song that isn't being processed out of the queue; the project stays |
| `POST /api/processing-queue/library` | Generates a library song's chart again: `folder`, `chart` as for `/api/song-library/open`. Starts at `lyrics`, so stems in the song's folder are used and missing ones separated |

The body of a retry, everything optional:

```json
{"from_step": "align", "settings": {"align": {"engine": "legacy"}}, "replace_done": false, "dry_run": false}
```

- Without `from_step` it starts at the step that failed: "retry as it was".
- `settings` stay with the song. `null` as a value goes back to the default.
- `dry_run` only answers what would run again.
- `artist` and `title` fill in what a song without tags is missing.
- Pasted lyrics: `{"settings": {"lyrics": {"source": "text", "text": "…"}}}`, `"hyphenated": true` when the text
  already has its syllables split.

### Memory of the loaded models

A model is loaded on first use and stays loaded, so the next song starts faster. `services/model_memory.py` keeps the
list and gives the memory back on request.

| Request | Does |
|---|---|
| `GET /api/memory` | `{resident_mb, loaded, working}`: what the engine holds (Linux only, else `null`), the kinds of models loaded, whether the queue is processing a song |
| `POST /api/memory/release` | Drops all loaded models; the next step that needs one loads it again. Returns `{waiting, released: [{model, mb}], resident_mb: {before, after}}`. While the queue works it only answers `waiting: true` and does it when the queue stops (with a pause: after the running step) |

`--unload-idle-minutes n` does the same by itself after n minutes without use. Off by default.

Measured 2026-12-17 on Linux, 16 cores, with one song of three minutes (MB resident, Demucs not included: it is a
process of its own, about 1.5 GB, and gone after its step):

| | MB |
|---|---|
| Engine just started | 78 |
| Idle after one song | 4300–4600 |
| Idle after one song with Whisper's lyrics, nothing released before | about 10300 |
| Idle after one song separated with RoFormer | about 9400 |
| Idle after one song with lyrics from Whisper `large-v3` | about 10200 |
| After a release | 450; 990 once Whisper (`medium`) was used. After RoFormer and `large-v3` not measured |
| After a restart (0.6 s in all) | 78 |

What the next song pays for it: after a release its tempo step takes as long as before and the models are loaded in
their steps (the aligner about 2 s); after a restart the libraries are loaded again too, about 3 s more in all. So an
idle engine is better restarted, and a release is for one that has to stay: a restart ends a pause and cuts open
requests. Only Linux returns freed memory to the system on request (`malloc_trim`); Windows and macOS weren't measured.

## Stages

### 1. Vocal separation
`services/vocal_separation.py`: Demucs v4 `htdemucs` with `--two-stems vocals`. The vocal output is trimmed or
padded to the exact length of the original. Can be skipped by uploading vocals directly.

**Optional: Mel-Band RoFormer** ("✨ Better separation" in Step 1; `services/roformer_separation.py`, Kimberley
Jensen's vocals model as ONNX by audiojs, MIT, 464 MB, downloaded on first use and SHA-256 checked). As Tune
Studio runs it: 8 s chunks every 6 s, crossfaded; the instrumental is the mix minus the vocals. About 2–3× the
song's length on the CPU (CoreML ran out of memory). Measured 2026-10-24 through the whole chain: on the 6
reference songs pitch is the same (within a semitone 79.8 → 79.5 %), misplaced syllables 7.3 → 8.9 % (all of it
Roxanne, 14 → 24 %); on the duet Amada Mia 118–123 → 141 notes on Tune Studio's pitch, octave off 27–32 → 11.
So it is a choice for hard songs (overlapping voices), not the default.
Run once more on 2026-12-17 through the queue (Linux, 16 cores, Roxanne, 3:07): 138 s with the download against 34 s with
Demucs; 78 instead of 72 % of the matched syllables within 0.2 s of the chart.

### 2. Transcription (lyric suggestion)
`main.py` `transcribe_stream`: WhisperX (faster-whisper, CPU, int8, batch size 4) with the model from the UI preset:
`fast` = small, `balanced` = medium, otherwise large-v3. WhisperX defaults apply: pyannote voice activity
detection, beam size 5, `condition_on_previous_text=False`.

**Two languages** (the session has `language2`): Whisper decodes with one language and *translates* lines sung in
another. `services/bilingual_transcription.py` transcribes the vocals once per language in passages of up to 8 s
and keeps, per passage, the version with the higher average log-probability (Whisper's own language detection
mistook several Italian lines of an English/Italian duet for English). About twice the time of one language.
Each language's passages are then aligned with that language's wav2vec2 model.

WhisperX then aligns **its own transcript** with a wav2vec2 model (English: `WAV2VEC2_ASR_BASE_960H`) to get word
and character timestamps, stored in the session. Fallback: vanilla Whisper with `word_timestamps=True` (word level
only, about 200 ms accuracy). The alignment also needs NLTK's `punkt_tab` sentence data, which WhisperX
fetches from GitHub on first use (into `~/nltk_data`); without it, it fails and the fallback runs.

The transcript is shown to the user as a starting point; "Find lyrics online" fetches the published lyrics from
LRCLIB (`services/lyrics_search.py`) into the right field. The user picks which field is used, and corrects words,
line breaks and hyphenation (`services/hyphenation.py`): a pyphen dictionary where one exists for the language,
one syllable per character for Chinese, Japanese and Korean, else a generic vowel rule (Latin script) or no
splitting (scripts without written vowels). English adds sung-syllable rules on top of pyphen (silent "e",
"-es"/"-ed", "-ing"). With a **second language** each line is split with the rules of the language it is in
(`line_languages`: langdetect's n-gram profiles compared between the two languages only, so short lines work;
an empty or unclear line takes the previous line's language). English/Italian duet: "co-se", "pre-se", "co-sì"
on the Italian lines, which English rules left whole ("cose": silent final "e").

### 3. BPM detection
`services/bpm_detection.py`: essentia when installed, otherwise librosa; octave correction; beat phase from the
original mix. After alignment, `refine_bpm` adjusts the BPM to fit the syllable onsets.

### 4. Pitch detection
`services/pitch_detection.py` `detect_pitches`: **FCPE** (neural pitch estimator for singing, ONNX, MIT, pinned)
over the whole vocal track, a pitch every 10 ms; librosa PYIN as fallback (`ULTRASTAR_PITCH_ENGINE=pyin`).

A syllable's pitch (`syllable_pitch`) is the median of the unrounded pitch over its **last two thirds** (singers
slide into notes from below), rounded to a semitone. Syllables without any pitch take the previous sung
syllable's pitch (`fill_unvoiced`), not a fixed C4.

**Notes (GAME)** (`services/game_notes.py`, see [ADR 0003](../decisions/0003-game-note-model.md)): after the
melisma split, openvpi's GAME transcribes each lyrics line into notes (the syllable starts as known boundaries)
and each syllable without a pitch of its own takes its longest voiced note; FCPE's median stays where GAME finds
none. Reference songs: pitch class 56 → 64 %, octave errors 4.5 → 3.0 %. `ULTRASTAR_NOTE_ENGINE=fcpe` turns it off.

Then the **octave check** (`fix_octaves`, after Tune Studio's `fixOctaves`) picks for every note a shift of
−1, 0 or +1 octave so the whole song costs least: leaps beyond a fifth between neighbours are expensive (cheaper
after a pause), moving a note costs, and leaving the song's range costs a little. It removes the pitch tracker's
octave slips. One octave at most, as in Tune Studio: with up to three, a duet's low male voice (heard by FCPE an
octave too low) was pulled two octaves up towards the female voice. The price: a note FCPE put several octaves
off (rare) is not brought back. Tune Studio additionally weighs the voice's harmonics per note (odd/even
harmonic energy: whether it really is that low or high). Ported and measured on 2026-10-24, it didn't help here
(reference songs 4.85 → 4.98 % octave errors; Amada Mia 35 → 36 of 97 low notes), so it isn't used.

After it, **repeated lines** (`fix_repeated_lines`): lines with the same words and number of notes (3+) are
compared note by note; where at least 60 % of the repetitions agree on a note, a repetition with that note one or
two octaves off is moved to it, if the rest of that repetition agrees too. Reference songs: octave errors
4.85 → 4.5 %. It can't help where the repetitions themselves disagree, as in a duet where the other singer
covers a line (Amada Mia: the pitch tracker follows the louder voice; the right note isn't in its output).
A spike filter (notes far from their line's median) was tried and dropped: it also "fixed" real octave leaps.

Measured on 6 reference songs (pitch class, octave ignored): FCPE 57.6 % exact / 77.3 % within a semitone;
PYIN 52.7 % / 70.5 %. Octave check: notes in the wrong octave 5.2 % → 4.4 %, jumps of more than an octave
inside a line 27 → 0. Melisma syllables can't match yet: one note per syllable (see `~` notes, plan step 4).

### 5. Syllable alignment
`services/syllable_alignment.py` `align_syllables` picks the engine (`ULTRASTAR_ALIGNMENT_ENGINE`, default `ctc`)
and falls back in this order: **forced alignment → WhisperX matching → energy-based**.

**Forced alignment** (`services/forced_alignment.py`, default): the user's final lyrics are timed directly
against the vocals, so a word Whisper missed still gets its real position.

1. Lyrics → words and syllables (`parse_lyrics`); each syllable romanised with **uroman** (any script, with the
   language's rules: "Привет" → "privet", "Mädchen" → "maedchen", as in MMS training) and reduced to the
   aligner's letters (a–z, `'`). Without uroman only Latin script works; others raise `UnsupportedText` → fallback.
   Numbers are spelled in the song's language for the aligner (`spell_numbers`, num2words: "12" → "dodici",
   years as years), `&` as the sung "and"/"und"/…; the chart keeps the text as written. Words without letters,
   digits or `&` ("—", "…") join their neighbour in `parse_lyrics` and get no note of their own.
2. **Emissions**: Tune Studio's singing fine-tune of the MMS aligner (`tuneperfect/tunestudio-aligner`, ONNX,
   pinned, checked by SHA-256 and kept in the data folder's `models/` —
   `services/model_store.py`, same for FCPE) over the whole vocal track in 30 s windows with 2 s context → letter log-probabilities every 20 ms.
   Cached per audio file in the session's `cache/` folder.
3. **Silence gate**: frames more than 30 dB below the song's loud singing (widened by 60 ms) can't hold letters.
4. **Viterbi search** (`forced_align`) for the best path of all letters, in order. A free `<star>` token before
   every word and after the last absorbs sound that isn't in the lyrics (ad-libs, outros).
5. Word times from the letter spikes; syllables split where their first letter is; a line's first or last word
   more than 0.8 s from its neighbour is pulled back (`pull_in_edges`). (`snap_to_voice` exists but is off: it
   measured worse.)
6. `confidence` = exp(mean log-probability) per word; `low_confidence` when it is below −2.

**WhisperX matching** (`services/alignment_whisper.py`, `legacy`):

1. Rebuild words from syllables and match each lyric word to a Whisper word in order, with up to 20 words of
   lookahead (`_match_words`).
2. Fill runs of unmatched words (`_fill_gaps_hybrid`) by interpolation or energy-based sub-alignment.
3. Split each word into syllables by WhisperX character timestamps, else proportionally.

> **Known limitation (legacy).** Timing comes from Whisper's transcript, not from the corrected lyrics. Where
> Whisper missed or misheard words, step 2 guesses their positions, which causes misplaced notes.
>
> **Known limitation (forced alignment).** Repetitive vocalise ("la la dee", "ooh") and backing vocals that
> repeat the lead can still make a section drift until the next clearly sung words, much less with the singing
> model than with the stock one. Lyrics that differ from what is sung ("la la dee" typed, "la da dee" sung) make it
> worse. See [known-issues.md](../known-issues.md).

### 6. Onset snapping
`services/onset_snapping.py`: moves each syllable start to the nearest spectral onset within a window. Only
applied after WhisperX matching; forced alignment snaps to the voice itself (onset snapping measured worse on it).

### 7. Melisma (`~` notes)
`services/melisma.py` `split_melismas`: after GAP, BPM refinement and line assignment (so those see syllables),
long syllables whose pitch moves are split into several timing entries: the syllable's text, then `~` (`~ ` at a
word end). A new note starts only where the pitch stays at least 1 semitone away from the current note for
0.12 s (hysteresis: vibrato doesn't split); first/last parts under 0.25 s are slides into or off the note and
are merged. Each part carries its own `pitch`. One timing entry per note keeps the .txt, MIDI and the editor's
re-quantisation (`rawTimings`) in step. Off with `ULTRASTAR_MELISMA=off`.

Measured on 6 reference songs: frame pitch (right pitch class over time) 42.3 → 44.9 %, within a semitone
53.3 → 56.1 %, syllable pitch 57.4 → 59.0 %; 218 `~` notes against 212 in the charts.

Syllables of 1 s or more (held notes, see 7a) are split finer, as hand fine-tuned charts do: up to 12 notes
(else 6) and slides from 0.1 s count (else 0.25 s). Ben Harper's long syllables: 72 → 105 notes (fine-tuned
chart 98) at the same pitch accuracy inside them (71.2 → 70.6 % exact, 83.6 → 84.0 % within a semitone);
Robert Post 98.0 → 98.8 %. Community charts split more coarsely: frame pitch there unchanged, more `~` notes.

### 7a. One note pipeline for the song and for a range
First **held notes** (`services/note_holds.py`): the aligner places letters, and a long-held vowel adds none, so
it ends the last word before a pause far too early (Ben Harper's final "sun": held 5.3 s, aligned 0.2 s; Robert
Post's "me": 5.6 s, 0.6 s). A syllable followed by at least 0.4 s of room grows while the pitch tracker hears a
pitch that moves smoothly (≤ 4 semitones between frames, ≤ 0.2 s unvoiced) and the voice is within 20 dB of the
syllable's peak, judged on the next 60 ms (after a short break the voice comes back quiet for a frame or two:
Ben Harper's "sun" at 3:23 stopped there, now 203.4–207.0 s, fine-tuned 203.5–207.0 s); consonant trimming then cuts such a note only 10 dB down (6 dB shortened "me" again). On the
two fine-tuned charts long notes cut short 2/20 and 3/19 → 1/20 and 1/19, other note ends unchanged (46 → 47 ms,
73 → 73 ms). `ULTRASTAR_HOLD_NOTES=0` turns it off.

Then melisma (7), GAME's notes, the final pitches and consonant trimming (7b) run in `services/note_pipeline.py`
`build_notes`, for the whole song (Generate) and for a range (the editor's "AI generate notes" on a loop,
`/api/segment-generate`). The range path used to have FCPE's median only (no GAME, octave check or trimming)
and returned one timing per syllable while its notes included melisma parts; it now returns one per note.

### 7b. Consonant trimming
`services/consonant_trim.py`, after the notes' pitches are decided (GAME, octave check) and frozen
(`freeze_pitches`): a note starts after the first voiced frame (FCPE), moved halfway towards where the aligner
hears the syllable's first vowel or sounding consonant (l, m, n, r, w; the alignment results carry each syllable's
`letters` with their times), so unvoiced consonants ("s", "sh", "f", "t", "k") are mostly left out. Halfway because
the two fine-tuned charts disagree: Robert Post (BPM 612) starts after the consonant (start error 48 → 35 ms at the
letter), Ben Harper (BPM 178) rather on it (44 → 69 ms); halfway gives 35 and 52 ms. It ends at the last voiced frame and where the loudness drops 6 dB below
its peak; inside a line it ends at least 140 ms before the next syllable. Melisma parts stay joined. That's how
notes are fine-tuned by hand. On two such charts (Ben Harper, Robert Post): start error 52/54 → 41/48 ms, end
error 164/139 → 61/45 ms; in the finished Robert Post chart note lengths +103 → +36 ms against the fine-tuned
one (the beat grid, 30 ms at BPM 494, takes part of the start gain). Community charts mostly keep consonants:
timing there is unchanged, and the pitch is decided before trimming because shorter notes made it ~2 points
worse. `ULTRASTAR_TRIM_CONSONANTS=0` turns it off.

### 8. Output
`services/generation_steps.py` `write` → `services/ultrastar.py`:

- **GAP** = start of the first syllable (beat 0 = first sung syllable).
- Notes are quantised to the beat grid. UltraStar BPM is 4× the musical BPM. See
  [ultrastar-grid-gap.md](ultrastar-grid-gap.md).
- Pitch per note from the PYIN track over the note's time span.
- Line breaks from the lyric lines; trailing spaces after words; mid-word syllables have no ending; apostrophes
  normalised to `’`. The downloaded file: see [ultrastar-grid-gap.md](ultrastar-grid-gap.md), "The Exported File".
- Also written: MIDI (`services/midi_export.py`) and a processing summary.

If a reference `.txt` is stored for the song, the result is compared to it automatically
(`services/reference_comparison.py` `compare_timing_ms`).

## Partial pipelines

| Feature | Endpoint | Stages run |
|---|---|---|
| Lyrics-only generation | `generate` (lyrics-only path) | Text and timing placeholders, no audio analysis |
| Segment preview | `segment-preview` | Whisper on a clip, text only |
| Segment regenerate | `segment-generate` | Pitch + alignment + melisma on a clip (Whisper only if forced alignment falls back), see [segment-regenerate.md](../features/segment-regenerate.md) |
| Analyze 5s | Step 4 | Pitch + local Whisper, see [vocal-tracing-strategy.md](../features/vocal-tracing-strategy.md) |
