"""Bringing the projects of another data folder (the old Creator Tool's) into this engine's.

The other folder is only read. Copied is what belongs to a project: its JSON, `uploads/<id>/`, `sessions/<id>/`, its
backups, and its files in `downloads/` and `sessions/` named in the JSON. The JSON's paths are changed to the copies;
those outside the data folder (the song's folder in the library) stay. The JSON is written last, so a project is here
completely or not at all.
"""

import json
import os
import re
import shutil
import tempfile
from typing import Callable, Dict, List, Optional

from utils.logger import log_step

FOLDERS = ("uploads", "sessions", "downloads")
OWN_FOLDERS = ("uploads", "sessions", os.path.join("sessions", "backups"))   # each has a folder per project
ID = re.compile(r"[A-Za-z0-9_-]{1,64}")
ACTIVE = ("waiting", "downloading", "separating", "lyrics", "generating")
SPARE_BYTES = 1_000_000_000      # stays free on the disk


class CannotImport(ValueError):
    pass


def check_folder(source: str, own: str) -> str:
    source = os.path.expanduser(source.strip())
    if not os.path.isabs(source):   # "" would be the folder the engine was started in
        raise CannotImport("Give the full path of the data folder.")
    source = os.path.realpath(source)
    if not os.path.isdir(os.path.join(source, "sessions")):
        raise CannotImport("This isn't a data folder of the Creator Tool: it has no sessions folder.")
    own = os.path.realpath(own)
    if _within(source, own) or _within(own, source):
        raise CannotImport("This is the folder this engine works in itself.")
    return source


def _within(path: str, folder: str) -> bool:
    return path == folder or path.startswith(folder.rstrip(os.sep) + os.sep)


def listing(source: str, here: Dict[str, dict], tags: Callable[[str], dict]) -> List[dict]:
    """The projects in `source`, newest first. `here`: this engine's sessions, `tags` song_tags.song_tags."""
    out = []
    for name in os.listdir(os.path.join(source, "sessions")):
        sid, ending = os.path.splitext(name)
        if ending == ".json" and ID.fullmatch(sid):
            out.append(_describe(source, sid, here, tags))
    return sorted(out, key=lambda row: row["created_at"], reverse=True)


def _describe(source: str, sid: str, here: dict, tags: Callable) -> dict:
    row = {"id": sid, "artist": None, "title": None, "state": "unreadable", "created_at": 0, "bytes": 0, "draft": False,
           "song_folder": None, "song_folder_exists": None, "missing": [], "already_here": sid in here}
    try:
        session = _read(source, sid)
    except (OSError, ValueError) as error:
        log_step("IMPORT", f"{sid}: can't be read ({error})")
        return row
    result, queue = session.get("result") or {}, session.get("processing_queue") or {}
    output = session.get("song_output") or {}
    folder = output.get("directory") or (os.path.dirname(session["library_chart"]) if session.get("library_chart") else None)
    files = files_of(source, sid, session)
    return {**row, "artist": session.get("artist"), "title": session.get("title"),
            # finished; in the queue and not finished; failed there; or a project left at some step
            "state": "generated" if result else "queued" if queue.get("state") in ACTIVE
                     else "failed" if queue.get("state") == "failed" else "unfinished",
            "created_at": session.get("created_at") or 0, "bytes": sum(os.path.getsize(os.path.join(source, f)) for f in files),
            "draft": bool(tags(result.get("ultrastar_content") or "").get("draft")),
            "song_folder": folder, "song_folder_exists": os.path.isdir(folder) if folder else None,
            "missing": [key for key in ("original_audio", "vocal_audio", "instrumental_audio")
                        if session.get(key) and _inside(source, session[key]) is None]}


def _read(source: str, sid: str) -> dict:
    with open(os.path.join(source, "sessions", f"{sid}.json"), encoding="utf-8") as f:
        session = json.load(f)
    if not isinstance(session, dict) or session.get("id", sid) != sid:
        raise ValueError("it isn't a project")
    return session


def _inside(source: str, path: str) -> Optional[str]:
    """Where the file or folder `path` lies in `source` ("uploads/…"), None when it isn't there. The folder may have been
    moved, or be reached by another name, since the path was written: what counts is the part from "uploads" on."""
    parts = [p for p in re.split(r"[\\/]+", path) if p]
    for at in range(len(parts) - 1, -1, -1):
        if parts[at] in FOLDERS and ".." not in parts[at:]:
            tail = os.path.join(*parts[at:])
            if at + 1 < len(parts) and os.path.exists(os.path.join(source, tail)):
                return tail
    return None


def files_of(source: str, sid: str, session: dict) -> List[str]:
    """The project's files, as paths in `source`. Not its JSON, and not its temporary files."""
    found = set()
    for folder in (os.path.join(folder, sid) for folder in OWN_FOLDERS):
        for root, folders, names in os.walk(os.path.join(source, folder)):
            if root == os.path.join(source, "sessions", sid):
                folders[:] = [f for f in folders if f != "temp"]
            found.update(os.path.relpath(os.path.join(root, name), source) for name in names)
    result = session.get("result") or {}
    for name in [*(session.get("generated_files") or []), *(v for k, v in result.items() if k.endswith("_file"))]:
        if isinstance(name, str) and os.path.basename(name) == name:
            found.add(os.path.join("downloads", name))
    for path in _paths(session):
        tail = _inside(source, path)
        if tail and not tail.endswith(".json"):
            found.add(tail)
    return sorted(f for f in found if os.path.isfile(os.path.join(source, f)))


def _paths(value) -> List[str]:
    """Every absolute path in a session."""
    if isinstance(value, dict):
        return [path for v in value.values() for path in _paths(v)]
    if isinstance(value, list):
        return [path for v in value for path in _paths(v)]
    return [value] if _is_path(value) else []


def _is_path(value) -> bool:
    return isinstance(value, str) and len(value) < 4096 and "\n" not in value and \
        (value.startswith("/") or re.match(r"[A-Za-z]:[\\/]", value) is not None)


def _moved(value, source: str, own: str):
    """`value` with the paths in `source` changed to the copies, also of files that are missing: nothing the engine does
    to the copy may reach the other folder."""
    if isinstance(value, dict):
        return {k: _moved(v, source, own) for k, v in value.items()}
    if isinstance(value, list):
        return [_moved(v, source, own) for v in value]
    if not _is_path(value):
        return value
    tail = _inside(source, value)
    if tail is None and _within(os.path.realpath(value), source):
        tail = os.path.relpath(os.path.realpath(value), source)
    return os.path.join(own, tail) if tail else value


def plan(source: str, own: str, ids: List[str], here: Dict[str, dict]) -> dict:
    """What copying these would do: {"import": [{id, artist, title, bytes}], "skipped": [{id, reason}], "bytes",
    "free_bytes", "enough_space"}."""
    todo, skipped = [], []
    for sid in dict.fromkeys(ids):
        if not ID.fullmatch(sid) or not os.path.isfile(os.path.join(source, "sessions", f"{sid}.json")):
            skipped.append({"id": sid, "reason": "not_found"})
        elif sid in here or any(os.path.exists(os.path.join(own, folder, sid)) for folder in OWN_FOLDERS):
            skipped.append({"id": sid, "reason": "already_here"})
        else:
            try:
                session = _read(source, sid)
            except (OSError, ValueError):
                skipped.append({"id": sid, "reason": "unreadable"})
                continue
            size = sum(os.path.getsize(os.path.join(source, f)) for f in files_of(source, sid, session))
            todo.append({"id": sid, "artist": session.get("artist"), "title": session.get("title"), "bytes": size})
    size, free = sum(row["bytes"] for row in todo), shutil.disk_usage(own).free
    return {"import": todo, "skipped": skipped, "bytes": size, "free_bytes": free, "enough_space": size + SPARE_BYTES <= free}


def copy(source: str, own: str, sid: str) -> dict:
    """Copy one project (`plan` says which can be) and return its session."""
    session = _read(source, sid)
    made: List[str] = []
    try:
        for name in files_of(source, sid, session):
            origin, target = os.path.join(source, name), os.path.join(own, name)
            if os.path.exists(target):
                if _stamp(origin) == _stamp(target):   # two projects use the same file
                    continue
                raise CannotImport(f"There is another file named {os.path.basename(name)} here already.")
            os.makedirs(os.path.dirname(target), exist_ok=True)
            made.append(target)
            shutil.copy2(origin, target)   # with its time, which the kept steps and the autosave compare
        session = _moved(session, source, own)
        session["imported_from"] = source
        if (session.get("processing_queue") or {}).get("state") in ACTIVE:   # nothing starts by itself
            del session["processing_queue"]
        _write(os.path.join(own, "sessions", f"{sid}.json"), session)
    except BaseException:
        for target in made:
            try:
                os.remove(target)
            except OSError:
                pass
        for folder in OWN_FOLDERS:
            shutil.rmtree(os.path.join(own, folder, sid), ignore_errors=True)
        raise
    log_step("IMPORT", f"{sid}: {session.get('artist')} - {session.get('title')}, {len(made)} files")
    return session


def _stamp(path: str) -> tuple:
    info = os.stat(path)
    return info.st_size, info.st_mtime_ns


def _write(path: str, session: dict) -> None:
    handle, pending = tempfile.mkstemp(dir=os.path.dirname(path))
    try:
        with os.fdopen(handle, "w", encoding="utf-8") as f:
            json.dump(session, f)
        os.replace(pending, path)
    except BaseException:
        os.unlink(pending)
        raise
