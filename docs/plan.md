# Plan: The great unification (Creator Tool and Ultrastar DJ in one app)

> **This is a working diary**, kept while the app was built. To install and use the app, read the
> [README](../README.md); to change it, [CONTRIBUTING.md](../CONTRIBUTING.md).

> **Status:** Current · **Last updated:** 2026-12-16

| | |
|---|---|
| **Approved** | 2026-12-16 (direction). Nothing is built yet; the stack is confirmed at the Phase 0 gate |
| **Goal** | One desktop app to create, review and sing UltraStar songs: Ultrastar DJ's library and party features, the Creator Tool's AI pipeline and editor, one interface |
| **Stack** | Tauri 2 + SolidJS 2 for the interface, a Rust core for media, audio, library and game, the existing Python backend for all AI processing |
| **Code** | A new repository of its own. The Creator Tool's and Ultrastar DJ's repositories are the sources and are not changed |

## 1. What we are building

Three everyday activities in one app, on one song library:

- **Create**: drop files or YouTube links, they are queued and processed with no further questions.
- **Review**: go through the drafts in the library, fix a chart in the editor, or retry one processing step with
  another setting when the automatic run failed.
- **Play**: sing the songs with everything Ultrastar DJ does today.

### Requirements (from the owner)

| # | Requirement | Where it is met |
|---|---|---|
| Q1 | The DJ app's song list is the place to find a song and adjust it | [§5.5](#55-one-library), Phases 2–4 |
| Q2 | Songs are queued and processed automatically by default | Phase 3; the queue exists today ([§2](#2-where-we-start)) |
| Q3 | Only when that fails: retry from a chosen step with a different configuration | [§6](#6-processing-queue-by-default-retry-from-a-step), Phases 1 and 3 |
| Q4 | The interface may change completely; both apps on Tauri + Solid 2.0 | [§5](#5-target-architecture) |
| Q5 | Reuse the processing technology as it is: models, their configuration, the logic. The current results stay | [§4](#4-engine-preservation-protocol) |

### Not in this plan

- New or changed AI algorithms, models or defaults (language auto-detection, new aligners, ONNX ports). They stay
  on the [backlog](../creator/docs/plans/backlog.md) and in future-stack.md, and come after the unification.
- A revision history with side-by-side comparison of charts. Replacing a chart takes a backup first (the existing
  backups); that is all for now.
- New review states beyond **Draft** and done. `#TAGS:Draft` is what both apps understand today.
- Mobile apps, online features, a plugin system.

## 2. Where we start

| | Creator Tool 5.0 | Ultrastar DJ 0.9.0-beta.5 |
|---|---|---|
| Shell and UI | Tauri 2 + Svelte 4, 25,200 lines; the editor is one 13,700-line component | .NET 10 + Avalonia 12, 27,500 lines of C# + 3,600 of XAML |
| Backend | Python 3.12 FastAPI sidecar on `127.0.0.1:8001`, 99 endpoints in `main.py` (6,900 lines), one service module per pipeline stage | in-process: `Core` 3,700 · `Media` 3,000 · `Audio` 1,700 · `Infrastructure` 1,600 · `App` 17,500 lines |
| Audio and video | `<audio>`, WebAudio, `getUserMedia` in the web view | libmpv (software render API, frames capped at 1280×720), PortAudio, own YIN port |
| Library | scans the Songs folder on request | SQLite (`songs`, `usdb_catalog`, `load_failures`), local folders + USDB, filters, search, 27k+ rows |
| Tests | 447 backend unit tests, 62 frontend tests, a local evaluation harness (`backend/eval/`) | 416 xUnit tests |
| Languages | English | 13 languages, 773 keys, flat JSON |
| Platforms | macOS, Windows; Linux installer disabled (WebKitGTK audio and keys), browser mode instead | macOS, Windows, Linux AppImage |
| Licence | GPL-3.0 | GPL-3.0 |

Things that already fit together:

- **The queue exists.** `backend/services/processing_queue.py` processes one song at a time through
  `downloading → separating → lyrics → generating`, saves its state in the session after every step, resumes after
  a restart, and skips every step whose output is already there. A failed song is marked `failed` with a message
  and the queue goes on. What is missing: a way to retry, per-song settings, and checkpoints inside `generating`.
- **A finished chart is already a library song.** The song autosave writes a game-ready folder into the Songs
  folder, marked `#TAGS:Draft`, with a `.ultrastar-creator` file holding the session id. Ultrastar DJ reads `#TAGS`
  and shows drafts (since `da8a41b`).
- **A library chart can already be opened for editing.** `POST /api/song-library/open` copies its media into a
  session, or resumes the session it came from.
- **The UI only talks HTTP to the backend** ([ADR 0001](../creator/docs/decisions/0001-keep-python-sidecar.md)), so another UI
  can use the same backend without changing it.
- **The same pitch detector twice.** The editor's sing-along uses `pitchy`; DJ's `YinDetector` is a port of
  `pitchy`. One native detector can serve the game and the editor.
- **DJ's phone pages are single HTML files** with no build step, its settings are JSON documents, its language
  files are flat JSON. All three can be reused as they are.

What stands in the way:

- **Ultrastar DJ left Tauri once**, and its rule is "No WebView. Ever." The two problems were YouTube inside an
  iframe: no choice of audio device, and one stream per window. Its own conclusion: "Both are properties of
  *browser-hosted media*, not of Tauri or Rust" (`docs/00-vision.md`). So the rule that carries over is narrower,
  see [§3](#3-principles).
- **The Creator Tool's weak spot is audio in the web view** (future-stack.md): silent or stalled
  players and double key presses on Linux, MIDI tones timed by the drawing loop. The same narrower rule answers it.
- **Generation is one function.** `generate_ultrastar_files` runs tempo, pitch, alignment, notes and writing in one
  call and keeps the results in memory until the end. Retrying from the middle needs checkpoints
  ([§6](#6-processing-queue-by-default-retry-from-a-step)).
- **The pipeline settings are environment variables** read by the services (`ULTRASTAR_ALIGNMENT_ENGINE`,
  `ULTRASTAR_PITCH_ENGINE`, `ULTRASTAR_NOTE_ENGINE`, `ULTRASTAR_MELISMA`, `ULTRASTAR_HOLD_NOTES`,
  `ULTRASTAR_TRIM_CONSONANTS`), so they apply to the whole process, not to one song.

## 3. Principles

1. **The engine is not rewritten.** The Python backend keeps its models, versions, defaults, fallback order and
   calculations. Unification work adds to it (stages, retry, per-song settings) and proves with tests that the
   default path gives the same charts ([§4](#4-engine-preservation-protocol)).
2. **No media in the web view.** No `<audio>`, `<video>`, WebAudio, `getUserMedia`, `MediaRecorder` or iframe for
   anything the user hears, sings into or is scored on, and no `setTimeout` or animation frame as a time source.
   The Rust core plays, records and keeps time; the web view draws. This replaces DJ's "no WebView" rule and
   answers the Creator Tool's audio problems.
3. **Rust owns the truth, the interface shows it.** Playback state, the clock, scoring, the library, devices and
   settings live in the core. No window holds state another window needs (DJ's rule today). Scoring never depends
   on a frame being drawn.
4. **One scheduler.** The Python queue stays the only place that decides which song is processed next. The core
   starts, watches and pauses the engine; it does not queue jobs itself.
5. **Port behaviour, not code.** For DJ, the docs `00`–`06` and the 416 tests are the specification. Where docs
   and code disagree (scoring formula, gate on RMS, analysis every 33 ms), the code and its tests win. Tests are
   ported first, then the code that makes them pass.
6. **Every phase ends usable, and both old apps keep working until the new one replaces them.** They share the
   same song folders and the same `#TAGS`, so work can move between them at any time.
7. **Few dependencies in the interface.** Solid 2.0 has been stable since November 2026 and parts of its
   ecosystem have not followed yet. The app needs no router and no component library; the song table's virtual
   scrolling is small enough to own.

## 4. Engine preservation protocol

Requirement Q5 is checked, not promised. This comes first and is useful whatever happens to the rest.

### 4.1 Freeze

- Tag the commit the baseline is taken from (`engine-baseline-1`).
- Write the full list of installed packages of the working environment per platform (`pip freeze`) to
  `backend/requirements-lock/<platform>.txt`. Today only part of it is pinned in `requirements*.txt`; the torch,
  onnxruntime and WhisperX versions live in the release workflow.
- Record the model files in use: name, revision, size, SHA-256 (the mirror and `game_notes.py` already check
  these).
- Write down the **default profile** in one place (`docs/architecture/pipeline.md`): Demucs `htdemucs`, lyrics from
  LRCLIB, pyphen hyphenation, forced alignment `ctc` → `legacy` → `energy`, pitch `fcpe` → `pyin`, notes `game`,
  melisma on, hold notes on, consonant trim on, chart BPM target 600. This is what "the default configuration"
  means everywhere below.

### 4.2 Golden songs

The six evaluation songs ([testing](../creator/docs/development/testing.md)) plus songs that cover what they lack: a German
song (the known gap), a duet, rap, a second-script song (Japanese or Chinese), a two-language song, one with long
melismas, one with difficult separation. About twelve. Audio stays local (`backend/eval/` is already ignored by
git for songs, cache and reports).

### 4.3 Two kinds of comparison

The models are not all repeatable (GAME differs from run to run, see the [backlog](../creator/docs/plans/backlog.md)), so one
end-to-end comparison is not enough.

| Check | How | Expected |
|---|---|---|
| **Replay** (the code around the models) | A baseline run records what every model returned (stems, alignment emissions, pitch track, GAME notes, LRCLIB text). A replay run feeds those recordings back in place of the models | The `.txt`, the timings and the summary are **byte-identical**. Any refactoring of `main.py` or `services/` must pass this |
| **Live** (models included) | Run the full pipeline three times on the baseline commit to measure how much each number moves by itself; then compare a candidate against that spread | Syllables and note count identical; onset, offset, pitch, BPM and GAP within the measured spread; the same alignment engine chosen |

Both are added to the existing harness (`python -m eval.run_eval`) as `--record`, `--replay` and `--compare`.
The replay check needs no models, so it can also run in CI on recordings of songs we may publish (our own test
recordings), and locally on the golden songs.

### 4.4 Rules for engine changes during the unification

- New behaviour goes in new functions in `backend/services/` with unit tests (the repository rule), and new
  endpoints next to the old ones. Existing endpoints keep their requests and responses: the Svelte app must keep
  working against the same backend until it is retired.
- A setting becomes a function parameter whose default reads the environment variable as today. Calling without
  it behaves exactly as before.
- No model, version or default changes inside a unification change. Such a change is its own piece of work with
  its own evaluation.
- The backend keeps its layout (it arrives in the new repository as a git subtree of this one), so improvements
  from the upstream Creator Tool can still be merged.

## 5. Target architecture

### 5.1 Processes

```
┌──────────────────────────── one desktop app (Tauri 2) ────────────────────────────┐
│                                                                                   │
│  Web views (SolidJS 2 + TypeScript)                                               │
│  ┌ The one window (D18) ───────────────────┐                                      │
│  │ Library · DJ · Creator · Editor ·       │                                      │
│  │ Settings · the game while a song runs   │                                      │
│  └──────────────────┬──────────────────────┘                                      │
│   transparent where video shows                                                   │
│  ┌──────────────────┴─────────── native video layer under the window ───────────┐ │
│  └──────────────────────────────────────────────────────────────────────────────┘ │
│                     │ commands, events, channels (typed)                          │
│  Rust core ─────────┴──────────────────────────────────────────────────────────── │
│   library (SQLite, scan, watch)   playback state, queue, game session, scoring    │
│   media (libmpv: game, visual, preview)        clock                              │
│   audio (mics, YIN, monitor mix, editor mixer, recorder)                          │
│   songbook server (phones)   USDB   settings   engine supervisor                  │
└───────────┬───────────────────────────────────────────────┬───────────────────────┘
            │ starts, watches, pauses                       │ HTTP (as today)
            ▼                                               │
   Python engine (the existing backend, unchanged role) ◄───┘ from the web view
   queue · sessions · separation · lyrics · alignment · pitch · notes · chart files
            │
   sidecars: yt-dlp, ffmpeg
```

- **The web view talks to the engine directly over HTTP**, as the Svelte app does (the engine's CORS list already
  allows the Tauri origin). Nothing is proxied through Rust: 99 endpoints keep working as they are.
- **The core talks to the engine only to run it**: start on first use of Creator mode (or at start when the queue
  has unfinished songs), check `/api/health` and the version, lower its priority and pause the queue while a song
  is sung, stop it on exit.
- **One engine process per data folder.** The engine keeps its sessions in memory, so two processes on the same
  folder would overwrite each other. The new app attaches to an engine that is already running and healthy
  instead of starting a second one. (The old Creator app kills whatever listens on port 8001 when it starts; it
  and the new app are not run at the same time. Development uses one backend started by hand, as today.)

### 5.2 Repository layout

The app is built in a new repository, `ultimate-karaoke` ([decision D8](#11-decisions)). The two
existing repositories are read as sources and stay as they are, so both old apps keep working whatever happens
there.

```
ultimate_karaoke/
├── apps/desktop/                 Tauri app
│   ├── src/                      SolidJS: library/ dj/ creator/ editor/ game/ settings/ ui/
│   └── src-tauri/                commands, windows, video layer, orchestration (uk-app)
├── crates/
│   ├── uk-core/                  ← UltrastarDJ.Core: songs, parser, beats, scoring, queue, rules. No I/O
│   ├── uk-media/                 ← UltrastarDJ.Media: libmpv, channels, media plan, frames, clock, YouTube
│   ├── uk-video-layer/           the layer that shows video frames under a window, one per system
│   ├── uk-audio/                 ← UltrastarDJ.Audio: devices, mics, YIN, monitor mix, calibration
│   │                               + new: editor mixer, synth, metronome, recorder
│   ├── uk-store/                 ← Infrastructure: SQLite, settings documents, scanner, watcher, backup
│   ├── uk-usdb/                  ← Infrastructure/Usdb
│   ├── uk-songbook/              ← Infrastructure/Songbook: HTTP server + the two phone pages as they are
│   ├── uk-engine/                starts and supervises the Python engine
│   └── uk-app/                   orchestration without Tauri (← the non-visual half of DJ's App/Services):
│                                   players and mics, the game session, playback, the editor's audio
├── packages/
│   ├── chart/                    ← frontend/src/lib of the Creator Tool: ultrastar, duet, regrid, checks, tags
│   ├── engine-client/            ← frontend/src/services/api.js, in TypeScript
│   ├── editor-model/             the editor's edits as pure functions with undo (parity list in PARITY.md)
│   ├── editor-view/              the piano roll drawn on a canvas
│   └── game-view/                the singers' screen drawn on a canvas
├── fixtures/charts/              charts with their expected reading, shared by the Rust, TypeScript and
│                                   Python readers
├── spikes/                       the six Phase 0 spikes, kept for the record
├── creator/                      ← the whole Creator Tool repository as a git subtree (upstream stays
│                                   mergeable). `creator/backend/` is the engine; its Svelte frontend
│                                   is the bridge until Phase 4 and is deleted then
├── languages/                    English and Polish (D14), shared by the app and the phone pages
└── docs/
```

The dependency rule of DJ's architecture stays: `uk-core` depends on nothing, the other crates depend on
`uk-core` only (`uk-usdb` and `uk-songbook` also on `uk-store`, where their settings documents are kept, as in
DJ's `Infrastructure`), and only the app wires them together. The app is `uk-app` (orchestration, testable without a
window) and `apps/desktop/src-tauri` (windows, commands and events around it).

### 5.3 The Rust core

| Area | Ported from | Notes |
|---|---|---|
| Song model, parser, beat maths, validator, search, facets | `Core/Songs`, `Core/Timing` | With its tests. Chart fixtures are shared with the TypeScript and Python parsers ([R10](#10-risks)) |
| Scoring, pitch matching, lane geometry, duet voices, phrase rating, podium | `Core/Game`, `Core/Players` | Pure functions; identical pitch samples must give identical scores (existing determinism test) |
| Playback rules and state machine, singing queue, guest requests, latency model | `Core/Playback`, `Core/Queue`, `Core/Songbook`, `Core/Timing` | |
| libmpv player, game / visual / preview roles, media plan (the six media cases), clock, clock follower | `Media` | Same options and the same lessons (shutdown order, polling `af-metadata`, EDL for YouTube streams). Software render API with the 1280×720 cap, as today |
| YouTube lookups: one per song, kept until they expire, "not a bot" pause, retry on 403 | `Media/YouTube*` | |
| Devices, mic engine and pipeline, YIN, monitor mixer, sync clicks, latency test | `Audio` | PortAudio through a thin binding is the default, because DJ's device knowledge was earned on it (WASAPI exclusive for mics, sinks by name on Linux, fixed 512-frame output block). `cpal` only if spike S3 shows it covers the same |
| **Editor audio** (new) | — | Decodes the session's audio into memory and mixes it itself: mix / vocals / instrumental with gains, note tones, metronome, loop, speed with pitch kept, scrub. Everything in one output stream, so tones and audio are sample-accurate |
| **Recorder** (new) | — | Mic to WAV for the editor's re-recording; the file goes to the engine's existing `/api/edit-vocal` |
| SQLite library, scanner, settings documents, backup, sidecar locator | `Infrastructure` | Same schema (now version 5) and the same JSON documents, so DJ's settings import by copying. New: a file watcher on the song folders |
| Songbook server | `Infrastructure/Songbook`, `App/Services/SongbookService` | `axum`; same routes, same pages, same texts endpoint |
| USDB client | `Infrastructure/Usdb` | |
| Engine supervisor (new) | Creator's `main.rs` | Start, health, version check, log file, priority, pause, stop |
| Orchestration: playback, displays, outputs, players, DJ mic, background music, updates | `App/Services` | The non-visual half of the 17,500 `App` lines |

### 5.4 The interface

- **SolidJS 2 + TypeScript + Vite**, no meta-framework. One bundle, one window (D18; the display windows built in
  Phase 1 are removed).
- **Modes in the main window**: DJ and Creator share the library; the editor opens over it. A mode is a piece of
  state, not a route.
- **Typed bridge.** Commands and events are generated from the Rust types (for example `tauri-specta`; check the
  current version at implementation time), so a changed command fails the TypeScript build.
- **Fast data is not reactive state.** The clock, meters and pitch samples arrive over a channel as compact
  messages and are drawn straight to a canvas. (DJ's rule: anything at 20 Hz or more bypasses bindings.)
- **The clock in the web view**: the core sends position, speed and its own timestamp about 20 times a second;
  the view measures the offset between the core's time and `performance.now()` once and extrapolates between
  messages. Display time is the clock minus the output latency, as in DJ's `LatencyModel`.
- **Design tokens** from DJ's `Tokens.axaml` become CSS variables; dark and light themes as today.
- **Texts**: English and Polish (D14), in DJ's format (flat JSON, English fallback, `⟦key⟧` for a missing key).
  Every text exists in both; the Creator's and the editor's texts are added to both.
- **Drawing the game**: one `game` module draws note lanes, sung fill, lyrics, progress and the score screen on a
  canvas. It is used by the game layer in the window and the editor's test singing.
- **Video**: frames from libmpv are drawn by a native layer under the web view, which is transparent there. The
  web view tells the core where the video goes (the whole window while a song is sung, a rectangle for the preview
  player). One decode feeds every place the video shows.

> **Change against the sketch approved in the thread:** there, the whole karaoke screen was drawn natively
> (wgpu). Here only the **video** is native and the lanes, lyrics and scores are drawn by the web view. Reasons:
> lyrics in every script need font fallback and shaping, which the web view has and a native renderer would have
> to rebuild; the single-screen mode shows the game inside the main window, where controls and game share one
> surface; and the editor's piano roll already proves that a canvas keeps up ("drawing, modals and the editor
> worked everywhere", future-stack.md). Spikes S1 and S5 measure it. If the web view cannot
> hold 60 frames a second over video on one system, that system gets the native renderer.

### 5.5 One library

- **The library is DJ's**: the SQLite `songs` table filled from the local song folders and USDB, with its search,
  filters, marks and details. It gains one column, `creator_session`, read from the folder's `.ultrastar-creator`
  file during the scan.
- **A file watcher** on the song folders updates a row when a chart is written, so a song the queue finishes
  appears (or changes) without a rescan. DJ has no watcher today; it rescans by hand.
- **Chart state** comes from the chart: `Draft` in `#TAGS`, or done. No second place to keep it.
- **Job state** comes from the engine's queue, live: queued, the current step with its percentage, needs
  attention, failed. It is not copied into SQLite. Songs that are queued but have no folder yet are shown as
  pending rows in Creator mode.
- **The Creator's Songs folder** becomes "the folder new songs go to": one of the library's local sources,
  chosen in the Add songs dialog and written to the engine through its existing `POST /api/song-settings`.
- **Opening a song for editing** uses the existing `POST /api/song-library/open`. USDB songs without local files
  are not editable.
- **Data folders.** The new app has its own folder (`UltimateKaraoke`) and imports DJ's settings documents once.
  Its engine keeps its data in `<app data>/creator`, apart from the old Creator app's `com.ultrastar.creator`;
  the old sessions are imported later (changed after spike S6, see the results in
  [Phase 0](#results-of-the-spikes-2026-12-17)).

## 6. Processing: queue by default, retry from a step

### 6.1 The default path does not change

Add songs → each becomes a session with `processing_queue.state = waiting` → the worker runs the steps with the
default profile → the chart is saved as a draft into the song folder → the next song. This is today's code path;
Phase 1 only cuts `generating` into steps that leave their results behind.

### 6.2 Steps and checkpoints

| Step | Output kept | Settings that can be overridden for one song (all exist today) |
|---|---|---|
| `download` | `original_audio` | another YouTube link or a local file |
| `separate` | `vocal_audio`, `instrumental_audio` | engine: `demucs` (default) or `roformer` |
| `lyrics` | `lyrics`, `lyrics_sources`, `parsed_lyrics` | source: LRCLIB (default), Whisper on the vocals (`fast` / `balanced` / `large-v3`), YouTube subtitles, pasted text; language and second language; hyphenation edited by hand |
| `tempo` | **new:** BPM and beat phase | — (BPM and GAP are corrected in the editor) |
| `pitch` | **new:** the pitch track (a file; it is large) | engine: `fcpe` (default) or `pyin` |
| `align` | **new:** raw syllable timings and the engine used; emissions are cached already | engine: `ctc` (default), `legacy`, `energy` |
| `notes` | **new:** timings after melisma, GAME notes, final pitches, consonant trim | note engine `game` (default) or `fcpe`; melisma, hold notes, consonant trim on or off |
| `write` | `result`: `.txt`, MIDI, summary | — |

Each step records in the session what it ran with: `{step, state, settings, input fingerprint, output, started,
finished, error}`. A step is reused when its settings and the outputs before it are unchanged. Otherwise it and
everything after it run again.

### 6.3 What changing something reruns

| Changed | Runs again | Reused |
|---|---|---|
| Audio (other link or file) | everything | — |
| Separation engine | `separate` and everything after; lyrics only if they came from Whisper on the vocals | download; lyrics from LRCLIB, subtitles or typed text |
| Lyrics text, language, hyphenation | `align`, `notes`, `write` | stems, tempo, pitch |
| Alignment engine | `align`, `notes`, `write` | stems, lyrics, tempo, pitch |
| Pitch engine | `pitch`, `notes`, `write` | stems, lyrics, tempo, alignment |
| Note settings | `notes`, `write` | everything before |
| Artist, title, cover, tags, video | `write` only, or just the song folder | everything |

### 6.4 Additions to the engine API

All new, next to the existing endpoints:

- `POST /api/processing-queue/{id}/retry` with `{from_step, settings}`: checks the step graph, clears what must
  run again, puts the song back in the queue.
- `POST /api/processing-queue/retry` for several songs with the same settings (retry fifteen failed alignments
  overnight).
- `POST /api/processing-queue/pause` and `/resume`: the worker stops between steps (a running separation is not
  cut off) and continues later.
- `DELETE /api/processing-queue/{id}`: take a waiting or failed song out of the queue.
- `POST /api/processing-queue/library` with a chart path: queue a library song for regeneration, with a backup
  of its chart first. A chart that is not a draft is only replaced after an explicit confirmation.
- `GET /api/processing-queue` gains the step list per song (state, settings, duration, error). The existing
  fields stay.
- `python main.py --port <n> --data-dir <path>`: optional, defaults as today.

Built in Phase 1. The exact requests and answers are in
[pipeline.md](../creator/docs/architecture/pipeline.md); `packages/engine-client` types them. Added on the way:
`dry_run` on a retry returns what would run again and what is reused; a queue row carries `library_chart` and
`autosave_error`; `/api/health` tells `pid` and `data_dir`; `/api/upload-mix` takes `keep_names`.

### 6.5 Needs attention

A song lands here when a step fails, with the step, the message and the actions that fit:

| Reason today | Offered |
|---|---|
| Artist or title missing | enter them → continue |
| No lyrics on LRCLIB | paste lyrics, or use Whisper on the vocals, or YouTube subtitles → continue from `lyrics` |
| Download failed | another link or a local file → continue from `download` |
| Lyrics do not fit the audio (alignment error) | edit lyrics, another alignment engine, or another separation engine |
| Any other error | the message, the log lines of that step, retry the step as it was |

Phase 5 adds reasons for charts that were written but look wrong (low alignment scores, the chart checks the
editor already has). Those songs stay playable drafts with a note saying what to look at.

## 7. Phases

Sizes are relative: **S** a few days of agent work with the owner checking, **M** one to two weeks, **L** several
weeks, **XL** months. The two XL items are the editor and the DJ port.

| Phase | Result the owner can use | Size | Where |
|---|---|---|---|
| 0 | Proof: the engine baseline, and the hard parts of the new stack measured on three systems. **Go / no-go** | M | `creator/backend/`, `spikes/` |
| 1 | Retry from a step, in today's Creator Tool (run from its copy in the new repository) | M | `creator/` |
| 2 | New app: the library with search, filters and a preview player, the engine started by the app | L | new app |
| 3 | Creator mode: add songs, queue, needs attention, fix and retry. Replaces the Creator's home screen | M | new app |
| 4 | The editor, opened from the library. Replaces the Svelte app | XL | new app |
| 5 | Singing: players, mics, displays, game, scores, queue. Test singing from the editor | XL | new app |
| 6 | Everything else DJ does: USDB, songbook, DJ mic, calibration, modes, updates, English and Polish | L | new app |
| S | **The sofa interface**: a TV and the phones around it, in place of the DJ shell (D21). Built on what Phases 2–6 ported | L | new app |
| 7 | One installer, migration, the old apps retired | M | new app |

Phases 0 and 1 are independent of the stack decision. Phase 1 can run while the spikes of Phase 0 are built.

### Phase 0: Baseline and spikes

**0A. Engine baseline** (in `creator/backend/` of the new repository), as in [§4](#4-engine-preservation-protocol):

- [x] Tag the baseline commit; write the package lists and model checksums.
- [x] Describe the default profile in `docs/architecture/pipeline.md`.
- [x] Collect the golden songs (`backend/eval/songs.yaml`, local).
- [x] `--record`, `--replay`, `--compare` in `eval/run_eval.py`, with unit tests for the comparison itself.
- [x] Three live runs to measure the spread per song; keep the report.

**0B. Spikes.** Small throwaway programs in `spikes/`, each answering one question with a number. Linux first:
it is the owner's system and the one where both apps had web view trouble.

| Spike | Question | Passes when |
|---|---|---|
| **S1 Video layer** | Can libmpv's frames be shown under a transparent web view, in three windows from one decode? | A YouTube video and a local video play in the main window (a rectangle) and two display windows at once; one download in the logs; web content on top stays sharp and clickable; resizing and fullscreen work. On Windows 10/11, macOS 14+, Fedora and Ubuntu (Wayland and X11) |
| **S2 Audio routing** | Two libmpv players on two devices at once, YouTube included, channel pairs on a multichannel interface | DJ's acceptance list for its media spike (`docs/02-media-engine.md`, last section), items 1–7 |
| **S3 Mics** | Capture per device and channel, YIN, samples to the web view | A SingStar dongle's two mics stay separate on all systems (WASAPI exclusive on Windows); tone to recognised note within DJ's ≈ 60 ms; a recorded sample sequence gives the same score every run |
| **S4 Editor audio** | Own mixer: stems, tones, metronome, loop, speed, scrub; playhead in the web view | A tone scheduled on a beat lands on the same sample as the audio at that beat; speed 0.5–1.0 keeps the pitch; the drawn playhead stays within one frame of the audio for ten minutes |
| **S5 Web view** | Does Solid 2 on each system's web view carry the interface? | 30,000 rows scroll smoothly; a canvas with two note lanes over video holds 60 frames a second at 1080p on a 2020-class laptop (DJ's target); Space arrives once; text entry with an input method works |
| **S6 Engine** | Start the unchanged backend from Rust, attach to a running one, lower its priority | Queue a song from the spike and get its chart; a second start attaches instead of starting again |

Per-system candidates for S1, in the order to try: a native surface in the same window under the web view
(Windows, macOS); a `GtkGLArea` or a Wayland subsurface under the WebKit widget (Linux); as a fallback on one
system, frames delivered into the page and drawn with WebGL at the 720p cap. Existing plugins do not solve
this (`tauri-plugin-libmpv` reports Linux embedding as not working), so the layer is ours.

**Gate.** The spike results are written into this plan, and the decision into a decision record
(`docs/decisions/0005-…`).

| Outcome | Then |
|---|---|
| All pass | Go as planned |
| S5 fails on frame rate somewhere, S1 passes | Go; that system's displays use a native renderer for the game view |
| Linux web view fails on keys or drawing | Go on macOS and Windows; for Linux evaluate Tauri's Chromium (CEF) runtime, whose state has to be checked then |
| S1 fails on a system with no fallback, or S2/S3 cannot match DJ | **No-go for DJ on Tauri.** Plan B: the Avalonia app stays the host and gets a Creator mode against the same engine (the first proposal in the thread). Phases 0A, 1 and the engine parts of 3 carry over unchanged |

#### Result of the engine baseline (2026-12-17)

Twelve golden songs are recorded. **Replay: 12 of 12 charts byte-identical** on the final Phase 1 code, including
retries from `tempo`, `pitch`, `align`, `notes` and `write`. The spread of three live runs was measured for four
songs (twelve would have taken too long): BPM and GAP never moved, the number of notes moved by 2 to 12, and 17 to
53 % of the pitches changed between two runs of the same code, because the separation is random on every run. So
the live check is weak and the replay is the check that counts. A cross-check closes the gap: the old code writes
identical charts from the new code's model answers and the other way round (12 of 12).

#### Results of the spikes (2026-12-17)

All six spikes pass on the owner's machine (Fedora 45, KDE, Wayland, WebKitGTK 2.54.3, PipeWire 1.6). **Nothing was
run on Windows or macOS, and Ubuntu only in a container**, and nobody has looked or listened yet: the numbers come from counters, captures
and recordings. Each spike's `RESULT.md` has the details and the steps for the owner.

| Spike | Verdict here | Measured | Open |
|---|---|---|---|
| [S1 Video layer](../spikes/s1-video-layer/RESULT.md) | Pass | One decode in three windows, every frame shown (483 of 483 at 1080p60) on the real 4K screen; clicks reach the page; the video trails a resized window by at most 22 px | Windows, macOS; a real Ubuntu machine. Later runs: a 213 s YouTube video played to its end (5276 of 5276 frames in each window); the subsurface also works under GNOME Shell 50 on Ubuntu 26.04, headless in a container |
| [S2 Audio routing](../spikes/s2-audio-routing/RESULT.md) | Pass, on virtual outputs | All seven items of DJ's list; drift after three minutes 37 ms (4 of 3,560 samples over 50 ms); channel pairs on a virtual 6-channel output | Two real outputs, a real multichannel interface, by ear |
| [S3 Mics](../spikes/s3-mics/RESULT.md) | Pass | Tone to note 60 ms as in DJ (median 48–51 ms); 100 of 100 runs give identical pitches; no allocation in the callback; the dongle's two channels differ | Voices in the two SingStar mics (they were off); WASAPI exclusive |
| [S4 Editor audio](../spikes/s4-editor-audio/RESULT.md) | Pass | 287 of 287 tones on the sample at six speeds; pitch within 3 cents; playhead at most 0.34 ms off over ten minutes | How slowed sound sounds |
| [S5 Web view](../spikes/s5-webview/RESULT.md) | Pass | 30,000 rows at 60 frames/s; the game canvas over playing 1080p video on the integrated GPU: 60.0 frames/s for a minute, none over 25 ms (measured in S1); Space once; input methods work; bridge delay 0.4 ms | The owner's keyboard; a real 2020 laptop |
| [S6 Engine](../spikes/s6-engine/RESULT.md) | Pass | Starts in 0.4 s; a second start attaches; a 125 s song charted in 88 s; priority lowered and restored | Priority and stopping on Windows and macOS |

Against the gate table this is the first row for Linux and "not known" for the other systems. The decision is in
[decision 0005](decisions/0005-one-app-on-tauri.md).

**What the spikes changed in this plan** (accepted):

- **Video layer per system**: a Wayland subsurface under the window on Linux/Wayland; a cairo widget on X11; a
  GtkGLArea as the fallback. Proposed and not run: a DirectComposition visual under WebView2 on Windows, a layer
  view under WKWebView on macOS ([proposal](../spikes/s1-video-layer/WINDOWS-MACOS.md)). Frames drawn in the page work
  everywhere measured but cost twice the processor time: the last resort. The layer is its own crate,
  `uk-video-layer`.
- **mpv's sound goes to `pipewire` on Linux, not `pulse`** (DJ prefers `pulse`): with `pulse` a third of a
  60 frames/s video is never shown. To be confirmed once on a real sound card.
- **YouTube is read in bounded pieces** through libmpv's stream callback, with the sound as a second track (not
  DJ's EDL); an external picture needs `cache=yes`. With yt-dlp 2026.10.21 YouTube cut a video off after about a
  minute; with 2026.12.06 a whole song plays. So the app keeps its own yt-dlp current. On a 403 the kept lookup
  is forgotten and repeated, at most twice, and reading goes on at the same byte.
- **PortAudio**, loaded at runtime and shipped with the app; not `cpal`. On Linux `PIPEWIRE_QUANTUM=512/48000`
  and a 50 ms buffer; the device list is ALSA's, matched by the name before `(hw:`.
- **Our own time stretch** for the editor (about 150 lines, no dependency).
- **Playback messages carry two times** (the song's position and the core's clock), sent 20 times a second and
  at once after a jump; the view extrapolates.
- **Interface**: Solid 2, canvas, own virtual scrolling; fonts are warmed before a song; the four key rules of
  [S5](../spikes/s5-webview/RESULT.md) apply to every screen. Windows on Wayland cannot be placed: a display is
  chosen with `fullscreen_on_monitor`.
- **Engine**: one engine per data folder, found through a lock and `engine.json`; it counts as dead only when its
  process is gone; the queue pauses and the priority drops while a song is sung. During development its data is
  `<app data>/creator` and its port 8011, so the old Creator app (port 8001, `com.ultrastar.creator`) is never
  touched; its sessions are imported later.
- **The noise gate works on fixed-size blocks**, a deliberate difference from DJ.
- **A microphone the sound server holds is opened through it** (found after the spikes): desktop Linux can keep
  a microphone open for good (Bazzite switches the suspending of idle sources off), and any program may take
  one. Such a microphone is opened through PipeWire under the same id, automatically, at about 20 ms more delay
  (measured: 0 drop-outs, channels separate, two receivers at once), and the players' view says so. The list
  hides no microphone: one that cannot be opened is shown with the reason.

### Phase 1: Retry from a step (in today's app)

Delivers Q3 early and proves the engine API before a new interface depends on it.

- [x] Split `generate_ultrastar_files` into step functions in `backend/services/` (`tempo`, `pitch`, `align`,
      `notes`, `write`), called in the same order with the same arguments. **Replay check byte-identical** before
      anything else changes.
- [x] Persist each step's output and its record ([§6.2](#62-steps-and-checkpoints)); large outputs as files under
      `sessions/<id>/`.
- [x] Settings as parameters with the environment variable as default
      ([§4.4](#44-rules-for-engine-changes-during-the-unification)); the queue can use RoFormer.
- [x] The step graph and its invalidation rules as a pure, tested function.
- [x] The endpoints of [§6.4](#64-additions-to-the-engine-api). The worker honours pause between steps.
- [x] A backup before a queued regeneration replaces a chart.
- [x] A small **Retry** dialog in the Svelte queue (step, settings, what is reused): enough to use and test the
      feature; it is replaced in Phase 3.
- [x] Remove the unused `workers/task_runner.py`, or note why it stays.
- [x] Update `docs/architecture/pipeline.md`, `docs/features/overview.md`; tests for every new function.

**Done (2026-12-17), in `creator/`:** 726 backend tests pass. A song that failed on lyrics was ready 55 s after
lyrics were pasted, without the 40 s separation running again; a finished song was re-aligned with `legacy` with
stems, tempo and pitch reused and its old chart backed up. Old behaviour that changed, all to protect library
songs: saving the settings writes only songs that already have an output folder or are ready in the queue; no
file already in a library song's folder is replaced or removed except the chart; a library song is saved to the
folder it was opened from; autosave errors are kept with the song. Not tested: RoFormer with its real model, real
YouTube downloads and subtitles, `large-v3`, Windows, macOS, the packaged build.

**Done when:** the replay check passes; the live check is within the spread; a song that failed on lyrics can be
continued with pasted lyrics without separating again; a finished song can be re-aligned with `legacy` and its
stems and pitch are reused (visible in the step list and in the time it takes).

### Phase 2: The shell and the library

- [ ] Workspace: Tauri app, crates, packages, CI (build and tests on three systems), formatting and lint rules.
- [ ] `uk-engine` starts the engine (`creator/backend/`) in development from the virtual environment and in a
      release from the installed engine folder.
- [ ] `uk-core`: song model, parser, beat maths, search, facets, validator, **with their tests ported first**.
- [ ] `uk-store`: SQLite schema, scanner, watcher, settings documents; import of DJ's settings.
- [ ] Typed bridge; the clock and meter channels.
- [ ] Interface: main window, design tokens, themes, language lookup with the two language files, the song table with
      virtual scrolling, search, filters with counts, column layout, details popup, marks.
- [ ] `uk-media`: the libmpv wrapper and the **preview player** on its own output device, local files and
      YouTube (one lookup per song), with the video layer from S1. This is the first production use of the media
      engine and deliberately small.
- [ ] Local sources only; USDB comes in Phase 6.

**Done when:** the owner's library opens, searches and filters like in DJ, songs can be previewed on a chosen
device, a chart changed on disk shows up without a rescan.

### Phase 3: Creator mode

- [ ] Mode switch DJ / Creator. In Creator mode a double-click opens the song for editing, the right panel is the
      processing queue, extra filters: Drafts, In queue, Needs attention.
- [ ] `packages/engine-client` from `api.js`.
- [ ] **Add songs**: drop files or a folder, paste YouTube links, search YouTube (the engine's search; results
      previewed with the native preview player, which replaces the `<video>` relay of
      [ADR 0004](../creator/docs/decisions/0004-youtube-preview-through-the-backend.md) in this app), pick library songs to
      regenerate. Language (remembered), destination folder, advanced settings closed by default. One button:
      **Queue n songs**.
- [ ] **Processing panel**: the current song with its step and percentage, what waits, pause and continue,
      remove.
- [ ] **Needs attention** with **Fix and retry**: the step list with durations, the reason, the settings that fit
      that step, what is reused, **Edit lyrics**, **Queue retry**. Several songs at once.
- [ ] First-use setup: the engine and its models (the existing `/api/setup/*` flow), with the models' licences.
- [ ] The engine pauses and drops in priority while a song is sung (takes effect in Phase 5; the switch exists
      now).
- [ ] **Bridge to the old editor** until Phase 4: "Edit" opens the Svelte editor for that session (the engine's
      browser mode, plus a `?session=` parameter in the Svelte app).

**Done when:** twenty songs dropped in the evening are drafts in the library the next morning, the ones that
failed say why, and each can be fixed and requeued without leaving the app. The Creator's home screen is no
longer needed.

### Phase 4: The editor

The largest single piece: a 13,700-line component with no component tests becomes a tested model with a thin
view. The feature list is [features/overview.md](../creator/docs/features/overview.md), the keys are
[features/shortcuts.md](../creator/docs/features/shortcuts.md), the manual checks are the
release checklist; together they are the parity list.

| Step | Content |
|---|---|
| **4a Model** | `packages/chart`: move `ultrastar`, `duet`, `regrid`, `chartChecks`, `songTags`, `editorTools`, `pitchUtils` with their tests, convert to TypeScript. New: the edit model as pure commands (move, resize, split, merge, delete, pitch, type, line break, singer) with snapshot undo and redo as today, all unit-tested |
| **4b View and playback** | Canvas piano roll (notes, lyrics, grid, waveform, playhead, custom scrollbar), zoom and scroll, the editor mixer from S4 for play, seek, loop and speed; waveform peaks computed in the core |
| **4c Editing** | Selection, drag and resize with pitch preview, context menus, the keyboard map, copy and paste, find, warnings with "next problem", flags, session notes, toolbar layout, the raw text editor |
| **4d Timing tools** | Grid alignment, set GAP, BPM tapper, downbeat offset, metronome, START and END, regrid on BPM or GAP change ([recalculation rules](../creator/docs/architecture/recalculation.md) unchanged) |
| **4e Voice tools** | Note tones, vocal mute, scrub, sing-along with the pitch trail and difficulty, vocal trace and pitch line (native YIN over the decoded vocals), mic choice and gain. All through the core |
| **4f Engine tools** | Segment regenerate, vibrato suggestion, cleanup sections, re-record and splice (native recorder), backups and auto-backup, USDB chart offer, song files, artwork, video, tags, draft / done, duet dialog, corrections |
| **4g Review flow** | Previous and next song within the library's current filter, "mark done and next", reprocessing options from the editor, save state per song |

**Done when:** every item of the parity list is ticked on all three systems, the golden songs open and save
without a difference in the `.txt` (round trip), and the owner has edited ten real songs in it. Then the Svelte
frontend and the Creator's Tauri shell are removed from `creator/`, and its docs are updated or archived.

### Phase 5: Singing

Port in the order of DJ's own first sprints, tests first each time.

- [ ] `uk-audio`: devices per system, mic engine and pipeline, YIN, rings, monitor mixer, sync clicks, latency
      test. Realtime rule as in DJ: nothing in an audio callback allocates, locks or logs.
- [ ] `uk-core`: scorer, pitch matching, lane geometry, duet voices, playback rules, latency model.
- [ ] `uk-media`: game audio and visual roles, the media plan for the six cases, the clock and follower,
      stems with their own gains, readiness rules.
- [ ] Orchestration: playback state machine, game session at 60 Hz, outputs, players, the game in the
      one window as in DJ's single-screen mode (no display windows, D18).
- [ ] Interface: Audio Output, Audio Input (players, mic test, calibration), the Game Player card,
      the singing queue; the game view (lanes, fill, lyrics, countdown, progress, effects, score screen with the
      podium).
- [ ] **Test singing from the editor**: play the song being edited through the real game view and scorer.
- [ ] The quality reasons for Needs attention ([§6.5](#65-needs-attention)).

**Done when:** a full evening can be sung in the new app in its one window, with four players, local and YouTube
songs, with DJ's sync test and calibration giving the same values as the Avalonia app on the same hardware.

### Phase 6: Everything else DJ does

USDB (login, catalog sync, texts on demand and offline), the songbook with requests, PIN and QR (no public link, D12)
code, the DJ phone page, DJ mic, background music, playback modes, practice speed, duet singer choice, output
and screen hot-plug behaviour, song marks and backup, yt-dlp update, logs and diagnostics, keyboard shortcuts,
all texts in both languages, the update dialog with "What's new".

The parity list is DJ's feature inventory (`docs/00-vision.md`) plus its roadmap up to the commit the port is
measured against (see [O3](#11-decisions)).

### Phase S: The sofa interface

What is built is in [docs/ui](ui/README.md): the approved drawings and thirteen rules (D21–D24). This phase
replaces what the user sees and how an evening is driven; it does not touch how a song is played, scored, stored
or made. Order (owner, 2026-12-18): the TV's singing and between-songs screens, then the phones, then the
settings, the Workshop's new look last.

**What changes underneath**

- **A microphone is a player slot.** `PlayerConfig` keeps its device, channel, gain, gate, mix, difficulty and
  delays and gets `mic_name`, a chosen `color` (a palette of eight) and a `mark` (plain, striped, dotted, ring).
  `singer_name` becomes "who holds it now". A `players` document written before loads unchanged.
- **Singers of the evening** are a list of names in the party state, each with the phone that added it, if any.
  A queue entry names its singers (and the duet voice of each) instead of slot numbers.
- **The microphone plan** is a pure function in `uk-core`: the next song's singers, who holds what, which
  microphones are connected → who takes which and who hands it over (the one they hold; else the one free the
  longest; else one held by somebody who does not sing next). A second one applies what was heard: every singer
  heard → ready; a voice in exactly one unexpected microphone before the start → the plan swaps.
- **"Heard"** comes from the microphone pipeline while the between-songs screen is up: a voice above the gate
  for a short time, per microphone.
- **The screen messages** carry for each lane the singer's name, the microphone's name, colour and mark, and
  the options "hide the notes" and "hide the points". Without a video the ground is the cover's colours.
- **One phone page.** `/dj` leads to `/`. Its API offers what DJ's two pages offered together, by singer name,
  plus naming a voice, Pass and Take, "Is this yours?", making a song, and the settings.
- **Removed when its replacement works:** the "dj" and "creator" modes, the preview player with its output and
  channel (the editor's video preview gets its own), the DJ microphone, the Game Player card, the game bar over
  a running song, `packages/dj-panels` (what the settings window needs of it moves to a new `packages/sofa`).

**Steps**, each ending with its checks rewritten and `crates/check-head.sh` passing:

- [ ] **S1 Singing.** `game-view` in the new look: one to four lanes sharing a fixed area, name, badge and points
      in the lane, colour and mark of the microphone, lyrics smaller, the time line at the bottom edge, nothing
      else; the cover's colours when there is no video, and a video that comes late fades in.
- [ ] **S2 Microphones and singers.** The model above; the start-of-evening and between-songs screens; the
      pause screen; the result for up to four; the hidden row (Sing, Songs, Workshop, Settings).
- [ ] **S3 The phone page.** Join with a name, songs, "who sings", queue, controls (sound and game),
      microphones, tonight, making a song with its progress.
- [ ] **S4 Settings.** The window on the TV and "Room" on the phone, every setting of today, sliders by rule 5.
- [ ] **S5 Workshop.** Making songs and the editor behind the hidden row, in the new look, nothing lost
      ([PARITY.md](../packages/editor-model/PARITY.md) stays the list).
- [ ] **S6 Removal** of what served the DJ, with the documents of an existing installation still loading.

**Done when:**

1. A check drives a whole evening through the phone API only: four named microphones, four singers of whom two
   have no phone, a queue with a duet, a microphone that changes hands, a song made from a phone. Before each
   song the plan names who takes which microphone, and while a song runs the page has no control on it.
2. Nothing of the DJ is left: no mode, no preview output, no DJ microphone, no `/api/dj` in the code, and the
   settings documents of an installation from before load without losing a microphone's values.
3. `crates/check-head.sh` passes and every text exists in English and Polish.

The owner checks each step live before the next one counts as begun.

**State on 2026-12-19, after the owner's first test by hand** (trial app on the build of 8538bb6): the start
screen is good; everything behind the row, the ⚙ and the QR code still showed the old interface, and two of
four microphones were not open. The owner: no stop until the whole app is in the new design. Therefore:

- S1 to S5 exist in the packages and on the phone server; what is missing is their place in the app. Order for
  the app: microphones, the settings window, the Workshop, the Songs page, the removal (S6), then the evening
  check, "keep" and making a song from a phone.
- **A microphone that has a device is on whenever its device is connected.** `active` of an old players
  document is read and ignored; "off tonight" and "forget" are the only ways out. The plan and the start screen
  name only microphones that are open.
- **The Songs page on the TV** (never drawn) is built in `packages/sofa` in the look of the Workshop: the whole
  library of today and tonight's queue, without the DJ's parts.
- S6 is released: "/" serves the new phone page first, so the QR code leads to it.
- The notes to sing are soft pills; the white or black bar style is gone (rule 2 in [docs/ui](ui/README.md)).

**State on 2026-12-19, evening** (build H, HEAD 41f75b1; `crates/check-head.sh` passes on it): the three "Done
when" hold, as reported by the finishing thread and not re-run by the overseer. Decided since the morning:

- The singers of the last song stay chosen for the next one, all of them, and over a restart; in a duet each
  keeps their voice.
- A duet's voices are shown by their names from the song's file (`#P1`/`#P2`), editable in the editor.
- The result screen follows `docs/ui/tv-result.html`; countdown, sync test and the phone's code are in the
  same look.
- **An evening ends by itself** when no song has been sung for 6 hours; the next song opens a new one.
  "Start session" and "End session" go.
- The singing screen shows no title and artist: only the time line with the time left and the next song.
- Pictures of the page taken by the checks leave out the video layer; the whole-window picture is the one to
  judge a singing screen by.

Open after build H: the Workshop's songs table in the new look, the points above, the dead "get ready" of the
DJ, formatting of what was written on 2026-12-19. Untested by anyone: real microphones in a room, a real
phone, a real TV, sound by ear, Windows and macOS at runtime.

**State on 2026-12-22** (build I from 197921a, install script from 7e2cfb5): the owner's word on the installed
build: "that works good".

- **Installed for the owner** with `tools/install-local.sh`: the app in `~/.local/share/ultimate-karaoke/`
  (binary, the engine's source as of the commit, `launch` with the 14 GB memory limit), a menu entry and
  `~/.local/bin/ultimate-karaoke`. Its data is the app's own folder, `~/.config/UltimateKaraoke`, begun as a
  copy of the trial's data; `local/owner-trial/` and its backups stay as they were. The engine's Python
  environment is not copied: it is this checkout's `.venv`, so the checkout must stay where it is.
- **The repository has a home**: `origin` is the owner's private GitHub repository `filipw01/ultimate-karaoke`
  (owner, 2026-12-22), and the work is a bb project of its own. The overseer pushes.
- **An evening**: no song for 6 hours ends it, and the first song after that opens a new one; looked at when a
  song starts and when the app starts.
- **`crates/check-head.sh` has seven steps**: the engine's load test (`background_gives_way_and_comes_back`)
  runs alone in the last one, `load`, and `cargo test` leaves it out.
- Left open on purpose when the round was closed: the Workshop's home page (still the old light look), the
  engine's own English messages in the Fix dialog, a capital after the colon in the Polish engine status, a
  name made before a change of language staying until the next song, two skips of "sing again" in
  `sofa_check.py`, `creator/engine.lock` copied by `--data-from` (empty, harmless).
- Ultrastar DJ and this app both serve phones on port 4747: whichever starts second has no phone page, and
  writes that to its log ("The songbook did not start").
- **Round of 2026-12-22, the owner's earlier requests.** The new phone page had dropped controls whose server side
  stayed (`/api/rate`, `/api/rating`, `/api/background`, `/api/preview`, `/api/audio`). The owner wants all of them
  back and more: rules 2 and 14 to 19 of [docs/ui](ui/README.md), search by artist or title on phones, the
  rating and play columns, no limit on requests, a screen that stays awake. Good as they are, by the owner's word:
  the QR code, hearing the microphones, skipping, hiding words, the speed round, difficulty per singer.

**State on 2026-12-23** (build app-12 from 8b2ee1d, installed on the owner's word; `crates/check-head.sh` passes on
it and it is pushed): every place of the row is a page (Songs with tonight's queue beside it, Singing sessions,
Workshop, Settings); the row, the foot and the ground stay while pages change, which a check watches frame by frame.
The light theme is only the content of the Workshop (since 1 January 2027 there is none: the whole app is dark). A phone can take a connected microphone whatever place the TV
shows. Songs that YouTube holds back wait in one line for phones and Workshop.

- Next: "Make this song" opens the add dialog without the words typed; the Microphones page in Settings is dense and
  its type small.
- Only the owner can test: real microphones and phones (an iPhone too), a real YouTube song, reading from the sofa.
- Known and left: phone orders waiting for YouTube are lost when the app closes; downloads started in the editor do
  not join the line; importing again from Ultrastar DJ brings back a removed session.

**Evening of 2026-12-23** (build app-14 from fd6f033, all checks pass, installed on the owner's word): the owner's wishes
after trying app-12. On the phone: the end of the queue is the first choice, everybody sings by default and that can be
changed in the queue and while a song is made, filters. On the TV: the decade filter, a readable points chart. Both: the
best hits first. The repository is prepared for publishing (README, licences, a setup proven on a clean clone except the
making of a song) and public with its full history since this evening, on the owner's word.

**State on 2026-12-24:** the app stands on its own (owner's word). The aligner and the pitch model come from their makers and
live in the app's models folder; the engine names Ultimate Karaoke on the network. The import from Ultrastar DJ and from the
Creator Tool is gone, and so are the Creator Tool's own desktop app, website and release tools. Both names remain in the
README's thanks, in THIRD-PARTY.md, in this diary, and in two file names that are still read: `.ultrastar-creator` in song
folders and `ultrastar-dj-backup.json` in backups. Documents this diary mentions without a link were removed that day.

**The phone page, 2026-12-24:** built anew, because going from song to song needed two tabs (owner). Four rounds of drawings;
the first two were arranged around controls and turned down, the third began with what an evening needs and how often. Its rules
are in [docs/ui](ui/README.md), rule 25. New in the program: covers for phones, a start that can be taken back, Undo after adding,
"Sing now" in one step. The page is joined from parts in `crates/uk-songbook/pages/sofa/`. So that nothing was left out, a
second agent listed all 161 things the old page did before it saw the design, and checked the new page against that list.

**Eight singers, 2026-12-28:** up to eight microphones (owner). Players 5 to 8 are in a file of their own, `players-more.json`, because
versions before this replace a list of players that has not exactly four. Eight lanes were measured before they were built: 99 % of the
pictures within 9 ms at 1080p and 4K. "10 dB louder than every other" does not find anybody when eight sing at once, so with more
than four open microphones a voice with a pitch of its own counts too; up to four it is as before, until it is tried with real
microphones. `CHECK_PART=eight tools/song-check.sh` (in `apps/desktop`) sings a duet of 5 and 3 in the real app. Not tried: eight real
people and microphones.

**Phones as microphones, 2026-12-28:** after a trial ([spikes/phone-mic](../spikes/phone-mic/RESULT.md)) built into the app (owner). A browser gives a
page the microphone only over HTTPS, so there is a second port for it (4849, opened at the first wish) with a certificate the app makes itself.
The sound comes by WebSocket, or by short requests where a browser refuses that; every block is placed by the phone's own count of
samples, 150 ms late, and the scoring takes that off. First it was not played over the speakers; now it is, by a second, shorter way
(owner). The page's part is a script of its own, loaded
when a phone may be wanted. Tested in the real app with one and two made-up phones, alone and beside two and four microphones. The
owner sang with an iPhone (Safari) the same day: no late, no missing block. Not tried: Android, several real phones.

**Between songs, 2026-12-28:** the next song was hard to find among everything else (owner). Four ideas were drawn, the one with the big cover was
drawn again with real songs and the app's own elements, and built ([docs/ui](ui/README.md), rule 27).

**Duets, 2026-12-28:** two voices' words side by side were easy to confuse (owner). Now they stand at the top and at the bottom of the screen with their
singers beside them, for every split from 1 and 1 to 7 and 1 ([docs/ui](ui/README.md), rules 2 and 26). Not tried: a real TV, a real song.

### Phase 7: Consolidation

- [ ] One installer per system; the engine as a component downloaded on first use of Creator mode, so people who
      only sing keep a small download. The engine keeps its current release build (PyInstaller, per
      architecture).
- [ ] The app checks the engine's version and offers its update.

  How the engine ships (engine thread's recommendation, 2026-12-17, accepted as the proposal):
  - its own signed archive per system with its own version, 0.5–0.9 GB, unpacked to
    `<app data>/engine/<version>/`; projects and models stay outside and survive updates;
  - a small signed manifest (version, address, size, checksum); size and licences are shown and nothing is
    fetched before a yes; models come later, when a step needs them (`--ask-before-downloads`);
  - a new version is unpacked beside the old one, verified, started once as a check, then switched to; the
    previous one stays as the way back; updates only when the queue is idle; each app version says which engine
    versions it accepts;
  - for comparison, the old app (v5.0.4) carries the engine inside its installer: 489 MB on Windows (`.msi`
    only, with a 2 GB limit), 625 MB on Apple Silicon, 870 MB on Intel Macs (older torch, experimental), Linux
    switched off;
  - built on Linux (2026-12-17, `creator/` `522f118`): 1.8 GB unpacked, 498 MB packed, answers after about 1 s;
    one golden song through it is within the spread of live runs (same BPM, GAP and lines; 340 and 352 notes
    against 345–356); Whisper and WhisperX work in it. The spec now leaves the build machine's libraries out,
    so by its files it needs glibc 2.28; a start on an old system (Ubuntu 20.04) is not tried. ffmpeg is
    inside, `ffprobe` is not and should be; yt-dlp and `qjs` are fetched after a yes; `~/.cache/numba` must be
    writable;
  - Apple Silicon only on macOS (D15). Open: whether macOS lets an engine run that the app downloaded. The
    start on an old Linux system is not tested: the owner tests on this system only.
- [ ] Ship a PortAudio built without assertions next to the app, as DJ does: the system's (Fedora's) can end the
      whole program when a source vanishes. Ship `qjs` (quickjs-ng) and a current yt-dlp, or fetch them after a yes.
- [ ] Updates through Tauri's updater (the Creator uses it today; DJ's Velopack channel ends with a last release
      that points to the new app).
  - Apple Silicon DMGs use GitHub releases and version-bound Minisign signatures. The app checks at launch
    and asks before installing. The first preview needs a manual upgrade. See [Mac releases](../tools/README.md#publishing-mac-updates).
- [ ] An import of DJ's settings, marks and saved party on first start (built; read back whole from a copy of
      the owner's real DJ folder). The Creator's projects are imported from the old app's data folder by choice
      (built: Settings, "Import projects…"; the owner's folder has 42 projects, 3.52 GB).
- [ ] Write the docs for the one app from the docs of both sources; one website.
- [ ] The two old repositories get a last release that points to the new app.

## 8. What is kept, moved, rewritten

| Kept as it is | Moved with small changes | Rewritten |
|---|---|---|
| `backend/` (services, models, eval, tests) | `frontend/src/lib/*` → `packages/chart` (TypeScript) | Svelte components → Solid |
| The chart format rules ([grid and GAP](../creator/docs/architecture/ultrastar-grid-gap.md), [recalculation](../creator/docs/architecture/recalculation.md)) | `api.js` → `packages/engine-client` | The editor component → model + canvas view |
| DJ's phone pages (`songbook.html`, `songbook-dj.html`) | DJ's English and Polish files + new keys | C# `Core`, `Media`, `Audio`, `Infrastructure`, `App/Services` → Rust |
| DJ's SQLite schema and settings documents | DJ's design tokens → CSS variables | XAML views and view models → Solid |
| The song folder layout and `#TAGS` | DJ's tests → Rust tests | Editor audio (WebAudio → native mixer) |
| yt-dlp, ffmpeg sidecars (no cloudflared, D12) | The release workflows | Sing-along and recording (`getUserMedia` → native) |

## 9. How we work

- A phase is cut into small steps, each ending with tests green and something the owner can check live. The owner
  checks live before a step counts as done (DJ's rule today).
- The behaviour docs are updated in the same change as the code.
- Engine changes run the replay check; changes to alignment, pitch or notes also the live check.
- The two source repositories are not changed. The copy of the Creator Tool in `creator/` is: Phase 1 (the engine
  and a small dialog in the Svelte queue) and the `?session=` parameter of Phase 3.
- Fixes that upstream makes to either app while this runs are merged: the Creator Tool through the subtree, DJ
  behaviour through the parity list.

## 10. Risks

| # | Risk | Answer |
|---|---|---|
| R1 | Native video under a web view does not work the same on three systems; Linux is the least certain | Spike S1 before anything is built, per-system candidates, a fallback, and a no-go path |
| R2 | WebKitGTK: the Creator's Linux installer is disabled because of audio and keys, and Linux is the owner's system | Audio leaves the web view (principle 2). Keys and drawing are measured in S5 on Fedora and Ubuntu first. Fallback: the Chromium runtime |
| R3 | The DJ port is large and full of fixes found the hard way (device names per system, WASAPI exclusive, mpv shutdown order, clock drift in the monitor mix) | The docs record these fixes; port doc by doc and test by test; keep the Avalonia app released until Phase 6 is done |
| R4 | The editor rewrite loses behaviour nobody wrote down | Parity list from three documents; the edit model gets tests the current editor never had; the owner edits real songs before the old one goes |
| R5 | Unification changes to `main.py` collide with upstream work on the pipeline | Additive changes, new code in new service modules, the replay check; offer Phase 1 upstream since it is useful there too |
| R6 | Solid 2.0 is weeks old; libraries lag | Principle 7; exact versions pinned |
| R7 | Rust is new to both projects (DJ chose C# partly for garbage collection and agent support) | The pure crates are a line-by-line port with tests; the unsafe parts (libmpv, PortAudio) sit behind two small wrappers, as in DJ; no audio callback shares memory without a ring buffer |
| R8 | Jitter between the core and the web view makes lyrics or the playhead stutter | The view extrapolates from timestamped clock messages; measured in S4 and S5 |
| R9 | AI processing during a party makes playback stutter | The queue pauses and the engine's priority drops while a song runs |
| R10 | Three chart parsers (Rust, TypeScript, Python) drift apart | One folder of chart fixtures with the expected result, read by all three test suites |
| R11 | Licences: the aligner (CC-BY-NC-4.0) and GAME (CC BY-NC-SA 4.0) are non-commercial, and DJ is used in bars | The engine is a separate download with its licences shown before it is installed; singing never needs it. Whether more is needed is [O4](#11-decisions) |
| R12 | The plan takes long and both apps move meanwhile | Phases 1 and 3 deliver the owner's main requests early; each later phase replaces one thing completely |

## 11. Decisions

### Made

| # | Decision |
|---|---|
| D1 | One app: Tauri 2 + SolidJS 2 + Rust core + the Python engine. **Go on Linux** (owner, 2026-12-17, [decision 0005](decisions/0005-one-app-on-tauri.md)). Windows and macOS are tested by the owner once everything works on Linux |
| D2 | The Python engine stays for good; no port of the pipeline to Rust or C# ([ADR 0001](../creator/docs/decisions/0001-keep-python-sidecar.md) continues) |
| D3 | "No media in the web view" replaces "no WebView" |
| D4 | The Python queue is the only scheduler; the default path is automatic; retries are per step |
| D5 | The library is DJ's SQLite library; chart state is `#TAGS`; job state comes live from the engine |
| D6 | The Creator workflow is built first (Phases 1–4), singing second (5–6) |
| D7 | No algorithm, model or default changes as part of this plan |
| D8 | The code lives in a new repository, `ultimate-karaoke` (owner, 2026-12-16). The Creator Tool comes in as a git subtree; Ultrastar DJ is read as the specification and ported, not copied |
| D9 | The app is called **Ultimate Karaoke** (owner, 2026-12-16): no "Ultrastar" in its name. UltraStar stays the name of the song format |

| D10 | yt-dlp's JavaScript runtime is **quickjs-ng**, shipped as `qjs` next to yt-dlp (2026-12-17): 1–2.5 MB against Node's 146 MB, builds for all three systems, about 2.5 s more per YouTube lookup. One real lookup gave the same formats as Node |
| D11 | The port follows Ultrastar DJ's newest local state, the branch at `ff2053f` (owner, 2026-12-17: "the latest local changes on this machine"; checked: it is the newest commit in any local branch or worktree, and its worktree is clean). Ported feature by feature in the order of the port status |
| D12 | **The songbook** on a new install: starts with the app, local network only, PIN off (owner, 2026-12-17). **No public link at all** (owner, same day): DJ's Cloudflare link is not carried over, so no `cloudflared` is shipped or started, and an imported DJ setting for it is dropped. Different from DJ, whose default is not started, public link on |
| D13 | **No app-wide difficulty.** Each player has their own, with a default on the player (owner, 2026-12-17), as DJ at `ff2053f` |
| D14 | **Two languages: English and Polish** (owner, 2026-12-17, confirmed). DJ's other eleven and its translation editor are not carried over; every text exists in both. Polish terms chosen by the owner: a line of lyrics is "wers", the chart "plik nut", a display "ekran", a part "Głos 1", "Ślad wokalu", "Pewność", "Detektor nie był pewny", "Śpiewający" |
| D15 | The engine on macOS is built for Apple Silicon only (owner, 2026-12-17) |
| D16 | The DJ search fault with accented letters is fixed here only; the Ultrastar DJ repository is not changed (owner, 2026-12-17) |
| D17 | Whisper's long lyric lines stay as the engine makes them; the passage length remains an optional per-song setting (owner, 2026-12-17) |
| D18 | **One window, one screen** (owner, 2026-12-17). The app never opens a window on a second screen: DJ's display windows, its Game Displays settings and the choice of single-screen mode are not carried over; the game shows in the one window while a song runs, as in DJ's single-screen mode. The display windows built in Phase 1 (S1 measured three windows from one decode) are removed; the video layer keeps the window, the preview rectangle and the editor's test singing |
| D19 | **The phone's DJ page is open like the guests' page** (owner, 2026-12-17, replacing the same day's "needs a PIN"): anybody on the network may be the DJ; with the party PIN off it needs no PIN, with it on it asks for the same PIN, as in DJ. No separate DJ PIN for now. Kept from the withdrawn rule: the waiting time after wrong PINs |
| D20 | **A song whose video is also its sound keeps time by the sound** (overseer, 2026-12-17; measured in [SOAK.md](../apps/desktop/tools/SOAK.md)). With a picture, mpv's `time-pos` is the frame about to be shown, 33–42 ms ahead of what is heard, so lyrics and scoring ran that much early on YouTube-only and video-only songs. The clock reads the sound's position (`audio-pts`) there. Deliberately different from DJ, which has the offset; songs with their own sound file are unchanged |
| D21 | **The interface is a TV and the phones around it** (owner, 2026-12-18, approved screen by screen): the drawings and rules in [docs/ui](ui/README.md). It replaces the shell ported from DJ: no DJ and Creator modes, no preview player and no second sound output, no DJ microphone, no Game Player card. Playback, scoring, the library, the engine and the editor's logic stay. Built in [Phase S](#phase-s-the-sofa-interface) |
| D22 | **Microphones have an identity, singers are names** (owner, 2026-12-18). DJ's four player slots become the microphones: each keeps its device, gain, gate, mix and delays and gets a name, a colour and a mark the household chooses. Who holds one changes during an evening. The queue names the singers, the app says before each song who takes which microphone, and points belong to the name. A singer needs no phone; without a name they sing as the microphone |
| D23 | **Every phone may do everything** (owner, 2026-12-18; D19 carried further): one phone page instead of a guests' page and a DJ's page. Queue, playback, volumes, speed, blind mode, naming voices, making a song and the settings are open to whoever is on the network, behind the party PIN if one is set |
| D24 | **Blind mode** (owner, 2026-12-18): hiding the words stays DJ's slider in six steps; hiding the notes and hiding the points until the end are new switches. Scoring is not changed by any of them |

### Open (none blocks Phase 0 or Phase 1)

| # | Question | Proposal |
|---|---|---|
| O1 | How the new repository relates to the upstream projects (both sources are forks of `retotito`'s) | Talk to upstream once the gate has passed, with the spike results in hand |
| O2 | Game view drawn by the web view over native video (this plan) or fully native (the sketch in the thread) | This plan's version, decided by S1 and S5 |
| O3 | Decided: see D11 |
| O4 | Is showing the model licences enough when the creating part ships next to an app used commercially? | Ask upstream, who chose the models; keep the engine optional either way |

## 12. First steps

1. Create the new repository and bring the Creator Tool in as a subtree.
2. Phase 0A there: tag, package lists, default profile, golden songs, record / replay / compare.
3. Spike S1 on Fedora (the least certain piece), then S5 and S4 there, then the other systems.
4. Phase 1, as soon as the replay check exists.
5. The gate: results into this plan, the decision record, then O1 and the workspace.
