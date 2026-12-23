# AI models

> **Status:** Current · **Last updated:** 2026-12-24

The models the app uses, and their licences.

| Model | Purpose | Status |
|-------|---------|--------|
| [FCPE](https://github.com/CNChTu/FCPE) by CN_ChiTu ([ONNX export](https://huggingface.co/tuneperfect/fcpe-onnx)) | Pitch detection (neural, for singing) | Downloaded in setup (~48 MB), MIT licence |
| PYIN (librosa) | Pitch detection fallback | Built-in |
| [Tune Studio aligner](https://huggingface.co/tuneperfect/tunestudio-aligner) by [Tune Studio](https://github.com/ZerNico/tunestudio): Meta's [MMS forced aligner](https://huggingface.co/MahmoudAshraf/mms-300m-1130-forced-aligner) fine-tuned on singing | Syllable timing: aligns your lyrics to the vocals | Downloaded in setup. Weights licensed **CC-BY-NC-4.0** (non-commercial) |
| [uroman](https://github.com/isi-nlp/uroman) by Ulf Hermjakob, USC ISI | Romanizes lyrics in any script for the aligner | Bundled. This project uses the universal romanizer software 'uroman' written by Ulf Hermjakob, USC Information Sciences Institute (2015-2020) |
| WhisperX | Lyric suggestions from the vocals; fallback timing | Optional (falls back to vanilla Whisper, then user lyrics) |
| openai-whisper | Transcription fallback | Optional (if WhisperX unavailable) |
| Demucs v4 | Vocal separation | Optional (can upload vocals directly) |
| [GAME](https://github.com/openvpi/GAME) by openvpi | Finds the sung notes | Downloaded in setup, non-commercial licence |
| Mel-Band RoFormer vocals model by Kimberley Jensen ([ONNX export by audiojs](https://huggingface.co/audiojs/mel-roformer)) | Better vocal separation | Optional, downloaded on first use |

## Where they are

The aligner, FCPE, GAME and RoFormer are in the data folder's `models/`, one folder each with its version in the name. The
aligner and FCPE (`services/model_store.py`) come from the makers' repositories at a pinned revision, checked by size and
SHA-256. A right copy in the Hugging Face cache, from any repository, is taken over at the engine's start or when a song
needs it, without the network: a hard link, or a copy on another drive. After that the cache can be deleted. Whisper, Demucs
and the word models stay in the shared caches (`~/.cache/huggingface`, `~/.cache/torch`).

## What is downloaded, and when

`services/downloads.py` lists everything the engine fetches to keep: purpose, source, size, licence.
`GET /api/setup/downloads` returns the list with what is already here; with a song's language and choices
(`?language=pl&lyrics=whisper`) only what that song uses, so an app can show it before it happens.

| When | What | Size | Licence |
|---|---|---|---|
| Setup | Demucs, Whisper medium, English word model, aligner, FCPE, GAME | 84 MB, 1.5 GB, 378 MB, 1.3 GB, 48 MB, 362 MB | MIT, MIT, MIT, CC-BY-NC-4.0, MIT, CC-BY-NC-SA-4.0 |
| First lyrics from Whisper, or alignment with WhisperX | NLTK `punkt_tab` (sentence data) | 4 MB | not stated |
| The same, in another language than English | That language's word model. fr, de, es, it | 378 MB | CC-BY-NC-4.0 (**non-commercial**) |
| | Vietnamese | 385 MB | CC-BY-NC-4.0 (**non-commercial**) |
| | Norwegian (no, nn) | 3.9 GB each | Apache-2.0 |
| | 32 other languages, among them Polish, Korean, Japanese | 1.3 GB each | mostly Apache-2.0; Danish has its own, Croatian, Galician, Hebrew and Hindi state none |
| Whisper model "fast" / "large-v3" chosen | faster-whisper small / large-v3 | 484 MB / 3.1 GB | MIT |
| Better separation chosen | Mel-Band RoFormer | 464 MB | MIT |
| First YouTube search, link or subtitles | yt-dlp, QuickJS-ng (latest versions) | 42 MB, 3 MB (Linux) | GPL-3.0-or-later (the built program), MIT |

When WhisperX fails, the original Whisper steps in and downloads its own copy of the chosen model, as large as the one
above. Whisper, the word models, `punkt_tab` and the YouTube tools come in whatever version is current; the others are
pinned and checked (`requirements-lock/models.json` has the checksums of what was used). Loading Whisper asks Hugging Face
for the current version each time when there is a network, and works without one. pyannote, part of WhisperX, would report
every use to its maker; the engine switches that off (`PYANNOTE_METRICS_ENABLED=0`).

### Asking first

Started with `--ask-before-downloads`, the engine downloads nothing by itself. Without it everything stays as described
above. `GET /api/health` has `asks_before_downloads`.

- A step that needs something missing fails before it does any work. The failed step and the queue item carry
  `downloads`: the entries of the list, each with `id`, `name`, `used_for`, `source`, `bytes`, `licence`,
  `non_commercial`. Requests outside the queue answer 409 with `error` and `downloads`; event streams send `downloads`
  in their error event.
- `GET /api/setup/downloads/{id}` downloads exactly one, as an event stream: `{phase: "download", percent, done, total}`,
  then `{phase: "done", download}` or `{phase: "error", message}`. A second request for the same one follows the first.
  Closing the stream stops the download, except for Whisper and the word models from Hugging Face: they go on, and a later
  request follows them.
- A retry without `from_step` then goes on at the failed step.
- Whisper's words need the language's word model only for their times, which only the alignments `legacy` and WhisperX
  use. `{"lyrics": {"source": "whisper", "word_times": false}}` takes the lyrics without it.
- Models are then loaded from the cache only, so a newer version isn't fetched either. The original Whisper, which steps
  in when WhisperX fails, isn't offered: the step fails with WhisperX's error. A missing GAME makes the notes step ask;
  without the option the notes are made without it. yt-dlp and QuickJS, once downloaded, still update themselves when a
  download fails.

> **Torch dependency:** WhisperX, openai-whisper, and Demucs all require PyTorch. If `torch` doesn't support your platform (e.g. older Intel Macs), the app still works — you just skip AI-powered transcription and vocal separation. Upload vocals directly and provide lyrics manually instead.
