# The song engine

Makes an UltraStar chart from a song: separates the voice, finds the words, times every syllable, finds the notes. A Python
program (FastAPI) that the app starts and speaks to over HTTP; it has no interface of its own.

| Folder | Contents |
|---|---|
| `backend/main.py` | The endpoints and the sessions |
| `backend/services/` | The steps and everything around them, one module each |
| `backend/tests/` | Unit tests: no models, no network |
| `backend/eval/` | Measuring results on real songs; recording and replaying a run |
| `backend/requirements-lock/` | The exact packages and model files it runs with |
| `docs/` | How it works and why: start at [docs/README.md](docs/README.md) |

Read [the overview](docs/architecture/overview.md) and [the pipeline](docs/architecture/pipeline.md) before you change a step.

## Run it

`tools/setup.sh` in the repository's root installs its Python and packages into `.venv`. From the root:

```sh
.venv/bin/python creator/backend/main.py --port 8011 --data-dir <folder>    # GET http://127.0.0.1:8011/api/health
(cd creator/backend && ../../.venv/bin/python -m pytest)
```

All options are in [commands.md](docs/development/commands.md), the kinds of tests in [testing.md](docs/development/testing.md).

## Rules

- The engine is not rewritten; changes are additions ([CONTRIBUTING](../CONTRIBUTING.md)).
- New logic goes into `backend/services/` as functions with tests. An endpoint in `main.py` only reads the request, calls them
  and builds the answer.
- What the alignment gives out (`syllable`, `start`, `end`, `confidence`, `is_rap`, `line_index`, `method`) stays as it is: pitch,
  tempo, GAP and the chart's writer depend on it.
- The rules of beats, GAP, BPM and line breaks are in [ultrastar-grid-gap.md](docs/architecture/ultrastar-grid-gap.md) and
  [recalculation.md](docs/architecture/recalculation.md). Change them together with the code.
- A change of the pipeline comes with numbers from the evaluation songs, before and after.

## Licence

[GPL-3.0](LICENSE). Tempo detection can use Essentia, which is AGPL-3.0. The AI models have licences of their own, some
**non-commercial**: [the list](docs/architecture/ai-models.md). Where this code comes from is in
[THIRD-PARTY.md](../THIRD-PARTY.md).
