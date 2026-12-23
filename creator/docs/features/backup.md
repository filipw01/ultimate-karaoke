# Backup Feature — Design Spec

> **Status:** Current · **Last updated:** 2026-06-23

## What is a backup?

A backup is a snapshot of the UltraStar `.txt` file at a point in time —
the same content that `save_editor_state` reconstructs from notes + BPM + GAP.
It does **not** back up audio files; only the song/note data.

---

## File Storage

```
backend/sessions/backups/<session_id>/backup_<unix_timestamp_ms>.txt
```

- One subfolder per session under `SESSIONS_DIR/backups/`
- Each backup is a plain `.txt` file named by Unix timestamp in milliseconds
- Max backups per session: **20** (oldest auto-deleted when limit is exceeded)
- Folder is created on first backup, deleted when session is deleted

---

## Backend

### New file: `backend/services/backup_service.py`

Pure functions — no FastAPI, no global state:

```python
get_backup_dir(session_id) -> str
list_backups(session_id) -> list[dict]   # [{ts, filename, size_bytes}] newest first
create_backup(session_id, txt_content) -> dict   # returns the new entry
delete_backup(session_id, ts) -> bool
restore_backup(session_id, ts) -> str    # returns txt_content
prune_backups(session_id, max_keep=20)   # called after every create
```

### New routes in `main.py` (tagged `backup`)

| Method | Path | Description |
|--------|------|-------------|
| `POST` | `/api/sessions/{id}/backup` | Create backup now — reads current `.txt` from session result |
| `GET` | `/api/sessions/{id}/backups` | List all backups (newest first) |
| `DELETE` | `/api/sessions/{id}/backup/{ts}` | Delete one backup by timestamp |
| `POST` | `/api/sessions/{id}/backup/{ts}/restore` | Restore: overwrite session state from backup |

### Session delete cleanup (`delete_session_endpoint`)

Add after `shutil.rmtree(upload_dir)`:

```python
backup_dir = os.path.join(SESSIONS_DIR, "backups", session_id)
if os.path.isdir(backup_dir):
    shutil.rmtree(backup_dir, ignore_errors=True)
```

### Storage manager (`get_storage_info`)

Add a `backups` list and `backups_size` to each session row:

```python
backup_dir = os.path.join(SESSIONS_DIR, "backups", sid)
backup_files = []
if os.path.isdir(backup_dir):
    for fname in sorted(os.listdir(backup_dir), reverse=True):
        fpath = os.path.join(backup_dir, fname)
        backup_files.append({"label": "backup", "path": fpath, "size": _file_size(fpath)})
backups_size = sum(f["size"] for f in backup_files)
# backups_size is included in total_size
# backup_files is returned as "backup_files" on the session row
```

---

## Auto-backup behaviour

- Timer always runs while editor is mounted
- On each tick: skip if `changedSinceLastBackup === false`
- `changedSinceLastBackup` resets to `false` after a successful backup
- `markChanged()` sets it to `true` — called on every edit
- If auto-backup is **disabled** in the modal, timer still runs but always skips
- No pause/resume on idle — simpler, and skipping is equivalent

---

## Restore flow

1. User clicks restore on a backup entry
2. Frontend calls `POST /api/sessions/{id}/backup/{ts}/restore`
3. Backend reads the `.txt`, parses it, overwrites `session["result"]` and re-saves session JSON
4. Backend returns `{ txt_content, notes, bpm, gap_ms }` (same shape as `save_editor_state` response)
5. Frontend calls `onRestore(data)` → the editor applies notes/BPM/GAP exactly like it does on initial load

---

## Constraints

- Max 20 backups per session (prune oldest on create)
- Backup files are plain UTF-8 `.txt` — no compression needed (typically 2–5 KB each)
- No backup-of-backup: restoring does not auto-create a backup first (user can click "Backup Now" before restoring)
