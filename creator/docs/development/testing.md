# Testing

> **Status:** Current · **Last updated:** 2026-12-16

Four levels, from fast to slow:

| Level | What | Needs | Runs |
|---|---|---|---|
| **Unit** | Pure logic: lyrics parsing, syllable timing, UltraStar writer and download format, hyphenation, reference parsing | `requirements-dev.txt` (no torch) | Every push / PR in CI, locally in < 1 s |
| **Slow** (`-m slow`) | Code that loads AI models | Full AI install + downloaded models | Locally, on demand |
| **Replay** (`eval.run_eval --replay`) | The whole default path on recorded model answers, byte for byte | A recording (see below) | Locally, after every change to the engine's code |
| **Eval** (`-m eval`) | Alignment quality on real songs against verified reference charts | Local songs (see below) | Locally, before changing the alignment |

Manual checks before a release are in the [release checklist](release-checklist.md).

## Running

```bash
cd backend
../.venv/bin/pip install -r requirements-dev.txt   # once

../.venv/bin/python -m pytest                       # unit tests
../.venv/bin/python -m pytest tests/unit/test_ultrastar_writer.py -k bpm   # one file / one test
../.venv/bin/python -m pytest --cov=services        # with coverage
../.venv/bin/python -m pytest -m slow               # model tests
```

The frontend's chart reader and writer (`frontend/src/lib/ultrastar.js`, duets included) have their own tests with
Node's built-in runner, no extra packages: `cd frontend && npm test` (`src/lib/*.test.js`). They mirror the
backend's `tests/unit/test_duet.py`; change both together.

## Layout

```
backend/
├── pyproject.toml          pytest config and markers
├── requirements-dev.txt    test dependencies
├── tests/
│   ├── conftest.py         shared fixtures (e.g. make_pitch_data), skips slow/eval by default
│   └── unit/               one file per service area
└── scripts/                manual scripts (not collected by pytest)
```

## Writing tests

- Test behaviour through the module's functions, with small hand-made inputs. Don't load audio in unit tests:
  build pitch tracks with the `make_pitch_data` fixture, word timings as plain dicts.
- Name tests as statements: `test_line_change_inserts_a_break_two_beats_after_the_last_note`.
- A test that needs models gets `@pytest.mark.slow`; one that needs local songs gets `@pytest.mark.eval`.
- **Known bugs** are written as `@pytest.mark.xfail(reason="Known gap: ...", strict=True)`. When someone fixes the
  bug the test passes, `strict` turns that into a failure, and the marker must be removed. Open gaps:
  - `parse_ultrastar_file` ignores standard `R`, `G` and `F` note lines, so reference comparisons skip rap and
    freestyle notes.
- Logic that sits inside an endpoint in `main.py` can't be unit-tested: move it into a function in `services/`
  first (as done for `format_for_download`).

## Record, replay, compare

Proof that a change to the engine leaves its charts alone. Two live runs of the *same* code differ (Demucs shifts its
input by a random time, GAME draws random numbers), so running a song before and after says little. `eval/run_eval.py`
therefore has two checks, both through the queue's default path, from the audio file to the chart:

| Check | What it does | Must be |
|---|---|---|
| **Replay** | Today's code on the models' recorded answers (stems, LRCLIB, emissions, pitch, GAME); no model runs | byte-identical: `.txt`, MIDI, summary, timings |
| **Live** | A new run with the real models against several runs of the old code | within the distance those have to each other |

```bash
cd backend
P=../.venv/bin/python
$P -m eval.run_eval --record base1          # live, 2–5 minutes per song; also base2, base3
$P -m eval.run_eval --replay base1          # after every refactoring: 10–20 s per song
$P -m eval.run_eval --replay base1 --retry-from tempo pitch align notes write   # and retries: what is reused is right
$P -m eval.run_eval --spread base1 base2 base3
$P -m eval.run_eval --record new1 && $P -m eval.run_eval --compare new1 --baseline base1 base2 base3
```

- `--songs "Name" …` takes only some songs; `--models-dir` says where GAME, the aligner and FCPE are installed (the installed app has it in
  its data folder under `models`).
- **Baseline runs are made with the old code**: from a `git worktree` or an export of the commit before the change.
- A replay that reports "another input" means the code asked a model something else than before. That is a change of
  behaviour even if the chart comes out the same.
- A recording holds the stems, about 50 MB per song, in `eval/recordings/` (ignored by git, like the reports).
- A deliberate change of the results fails the replay by design: record a new baseline with it.

**Frozen environment.** `requirements-lock/<platform>.txt` is the `pip freeze` of the environment the baseline was made
with, `requirements-lock/models.json` the model files. `python -m eval.lockfile` writes both, and stops when
an installed model isn't the file the code pins.

## Evaluation songs

Evaluation uses community charts that are **not** made by this tool, with their audio. Audio is copyrighted and stays
local: `backend/eval/songs.yaml`, `backend/eval/cache/` and `backend/eval/reports/` are gitignored. The harness
itself is planned in [plans/forced-alignment.md](../plans/forced-alignment.md) (Phase 1.3). `eval/songs.example.yaml`
explains the entries. For record and replay the set should also have a German song, a duet, rap, a song in another
script, one in two languages, long melismas and a difficult separation.

Current set (from `~/Music/UltraStar Deluxe/`): Alicia Keys – Fallin', Chrystal Waters – Gypsy Woman,
Lenny Kravitz – I'll Be Waiting, The Cardigans – Lovefool, The Police – Roxanne, U2 – Beautiful Day.
A German song is still missing.
