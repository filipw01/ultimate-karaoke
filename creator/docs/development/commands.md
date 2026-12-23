# Commands

> **Status:** Current · **Last updated:** 2026-12-24

From the repository's root, after `tools/setup.sh`:

```bash
.venv/bin/python creator/backend/main.py --port 8011 --data-dir /path/to/data
```

`/api/health` says which engine answers: its `pid` and `data_dir`. Two engines must not share a data folder. The app starts its
own engine; give another one its own port and data folder (sessions, uploads, models).

| Option | |
|---|---|
| `--port <number>` | 8001 without it |
| `--data-dir <folder>` | Beside the code without it, which is only for development |
| `--unload-idle-minutes 10` | Gives the memory of the loaded models back after ten minutes without use (off by default, see [Memory of the loaded models](../architecture/pipeline.md#memory-of-the-loaded-models)) |
| `--ask-before-downloads` | Downloads nothing by itself: a step that needs a model or tool that isn't here fails and says which ([Asking first](../architecture/ai-models.md#asking-first)) |
| `--hold-on-refusal` | Once YouTube takes this computer for a robot, the queue's other downloads wait until `POST /api/processing-queue/downloads` allows them, one at a time (off by default; the app asks for it) |

Get the models before the first song: `.venv/bin/python creator/backend/download_models.py`.
