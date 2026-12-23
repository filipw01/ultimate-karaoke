# Projects from another data folder

> **Status:** Current · **Last updated:** 2026-12-17

Copies projects from another data folder, such as another computer's, into this engine's (`--data-dir`). The other folder is
only read. Code: `services/session_import.py`; the screen is `apps/desktop/src/creator/import-projects.tsx`.

| Request (JSON, the app's own origin) | Answer |
|---|---|
| `POST /api/session-import/list` `{folder}` | `{folder, sessions, bytes}`; each with `id`, `artist`, `title`, `state` (`generated`, `queued`, `failed`, `unfinished`, `unreadable`), `created_at`, `bytes`, `draft`, `song_folder`, `song_folder_exists` (`null` when it was never saved to the library), `missing` (audio files that are gone), `already_here` |
| `POST /api/session-import` `{folder, ids}` | What it would do: `{import, skipped, bytes, free_bytes, enough_space, dry_run: true}`. `skipped` has a `reason`: `not_found`, `already_here`, `unreadable`, `failed` |
| the same with `"dry_run": false` | Copies them. For progress, send the ids one by one |

- Copied is all that belongs to a project: audio, lyrics, chart, backups, kept steps. Not its temporary files, the
  models, the settings or the USDB login. Files are copied, not linked: the same space again.
- Every path in a project is changed to the copy. The song's folder in the library stays where it is, so **both projects then
  save to the same song there**: use only one of them for it from then on.
- A song that was waiting in the other queue arrives as a project and doesn't start by itself.
- A project is here completely or not at all. One that is here already is never overwritten.
- Charts from versions before the draft tag have none, so they count as done.
