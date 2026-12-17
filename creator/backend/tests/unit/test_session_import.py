"""Projects of another data folder: listed and copied, never changed there. The folder here is made up."""

import asyncio
import json
import os

import pytest
from fastapi import HTTPException

from services import session_import
from services.song_tags import song_tags


def snapshot(folder):
    out = {}
    for root, folders, names in os.walk(folder):
        for name in [*folders, *names]:
            path = os.path.join(root, name)
            info = os.stat(path)
            out[path] = (info.st_mtime_ns, info.st_size, open(path, "rb").read() if os.path.isfile(path) else None)
    return out


def put(path, text="x"):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    os.utime(path, ns=(1_700_000_000_123_456_789, 1_700_000_000_123_456_789))
    return str(path)


@pytest.fixture
def old(tmp_path):
    """Three projects as the old app leaves them: finished and saved in the library, waiting in the queue, unfinished."""
    old, library = tmp_path / "old", tmp_path / "songs" / "Singer - Done"
    library.mkdir(parents=True)

    def session(sid, **more):
        mix = put(old / "uploads" / sid / "mix.wav", "mix" * 10)
        data = {"id": sid, "artist": "Singer", "title": sid, "original_audio": mix, "created_at": 1, **more}
        put(old / "sessions" / f"{sid}.json", json.dumps(data))
        return data
    put(old / "sessions" / "done" / "steps" / "align.json", "{}")
    put(old / "sessions" / "done" / "temp" / "clip.wav")
    put(old / "sessions" / "backups" / "done" / "backup_1_a.txt")
    put(old / "downloads" / "song_done.txt")
    put(old / "downloads" / "old_done.mid")
    put(old / "downloads" / "someone_elses.txt")
    vocals = put(old / "uploads" / "done" / "vocals.wav", "vocals")
    session("done", created_at=3, vocal_audio=put(old / "sessions" / "vocal_patched_5.wav"), original_demucs_vocal=vocals,
            processing_queue={"state": "ready", "added": 1}, generated_files=["old_done.mid"],
            result={"txt_file": "song_done.txt", "midi_file": "gone.mid",
                    "ultrastar_content": "#TITLE:Done\n#TAGS:Draft\n: 0 1 0 a\nE\n"},
            song_output={"directory": str(library), "path": str(library / "done.txt"),
                         "media": {"VOCALS": {"name": "v.mp3", "signature": [vocals, 6, 5]}}})
    session("queued", created_at=2, processing_queue={"state": "waiting", "added": 2},
            vocal_audio=str(old / "uploads" / "queued" / "lost.wav"))
    session("left", song_output={"directory": str(tmp_path / "songs" / "removed")})
    put(old / "sessions" / "broken.json", "{")
    put(old / "sessions" / "notes.txt")
    return old


@pytest.fixture
def own(tmp_path, monkeypatch):
    import main
    own = tmp_path / "own"
    for name in ("sessions", "uploads", "downloads"):
        (own / name).mkdir(parents=True)
        monkeypatch.setattr(main, {"sessions": "SESSIONS_DIR", "uploads": "UPLOAD_DIR", "downloads": "DOWNLOADS_DIR"}[name],
                            str(own / name))
    monkeypatch.setattr(main, "_DATA_DIR", str(own))
    monkeypatch.setattr(main, "sessions", {})
    return own


class Json:
    headers = {"origin": "tauri://localhost", "content-type": "application/json"}

    def __init__(self, body):
        self.body = body

    async def json(self):
        return self.body


def ask(name, **body):
    import main
    return asyncio.run(getattr(main, name)(Json(body)))


def test_the_list_says_what_is_there_and_changes_nothing(old, own):
    before = snapshot(old)
    found = ask("list_importable_sessions", folder=str(old))
    rows = {row["id"]: row for row in found["sessions"]}
    assert [row["id"] for row in found["sessions"]] == ["done", "queued", "left", "broken"]
    assert {sid: row["state"] for sid, row in rows.items()} == {
        "done": "generated", "queued": "queued", "left": "unfinished", "broken": "unreadable"}
    assert rows["done"]["draft"] and (rows["done"]["artist"], rows["done"]["title"]) == ("Singer", "done")
    assert rows["done"]["song_folder_exists"] is True and rows["left"]["song_folder_exists"] is False
    assert rows["queued"]["song_folder"] is None and rows["queued"]["song_folder_exists"] is None
    assert rows["queued"]["missing"] == ["vocal_audio"] and rows["done"]["missing"] == []
    assert rows["left"]["bytes"] == 30 and found["bytes"] == sum(row["bytes"] for row in rows.values())
    assert snapshot(old) == before


def test_nothing_is_copied_unless_dry_run_is_turned_off(old, own):
    before = snapshot(own)
    plan = ask("import_sessions", folder=str(old), ids=["done", "left", "nobody", "../done", "broken"])
    assert plan["dry_run"] and [row["id"] for row in plan["import"]] == ["done", "left"]
    assert {row["id"]: row["reason"] for row in plan["skipped"]} == {
        "nobody": "not_found", "../done": "not_found", "broken": "unreadable"}
    assert plan["enough_space"] and plan["bytes"] == sum(row["bytes"] for row in plan["import"])
    assert snapshot(own) == before


def test_a_copied_project_is_complete_and_points_only_to_its_copies(old, own):
    import main
    before = snapshot(old)
    done = ask("import_sessions", folder=str(old), ids=["done", "queued"], dry_run=False)
    assert [row["id"] for row in done["import"]] == ["done", "queued"] and done["skipped"] == []
    assert snapshot(old) == before
    files = {os.path.relpath(path, own) for path in snapshot(own) if os.path.isfile(path)}
    assert files == {"sessions/done.json", "uploads/done/mix.wav", "uploads/done/vocals.wav", "sessions/vocal_patched_5.wav",
                     "sessions/done/steps/align.json", "sessions/backups/done/backup_1_a.txt", "downloads/song_done.txt",
                     "downloads/old_done.mid", "sessions/queued.json", "uploads/queued/mix.wav"}
    for sid in ("done", "queued"):
        saved = json.loads((own / "sessions" / f"{sid}.json").read_text())
        assert saved == main.sessions[sid] and saved.pop("imported_from") == str(old)
        assert str(old) not in json.dumps(saved)          # not even for a file that is missing
    session = main.sessions["done"]
    assert session["original_audio"] == str(own / "uploads/done/mix.wav") and os.path.isfile(session["vocal_audio"])
    assert os.stat(session["original_audio"]).st_mtime_ns == 1_700_000_000_123_456_789     # the kept steps still count
    assert session["song_output"]["directory"].endswith("songs/Singer - Done")             # the library isn't copied
    assert session["song_output"]["media"]["VOCALS"]["signature"][0] == str(own / "uploads/done/vocals.wav")
    assert session["processing_queue"]["state"] == "ready"
    assert "processing_queue" not in main.sessions["queued"]                               # nothing starts by itself


def test_a_second_import_skips_what_is_here(old, own):
    ask("import_sessions", folder=str(old), ids=["left"], dry_run=False)
    assert ask("list_importable_sessions", folder=str(old))["sessions"][2]["already_here"]
    (own / "uploads/left/mix.wav").write_text("changed here")
    again = ask("import_sessions", folder=str(old), ids=["left"], dry_run=False)
    assert again["skipped"] == [{"id": "left", "reason": "already_here"}] and again["import"] == []
    assert (own / "uploads/left/mix.wav").read_text() == "changed here"


def test_a_copy_that_fails_leaves_nothing_and_the_others_go_on(old, own, monkeypatch):
    import main
    real = session_import.shutil.copy2

    def full(source, target):
        if source.endswith("backup_1_a.txt"):
            raise OSError("No space left on device")
        return real(source, target)
    monkeypatch.setattr(session_import.shutil, "copy2", full)
    result = ask("import_sessions", folder=str(old), ids=["done", "left"], dry_run=False)
    assert [row["id"] for row in result["import"]] == ["left"]
    assert (result["skipped"][0]["id"], result["skipped"][0]["reason"]) == ("done", "failed")
    assert list(main.sessions) == ["left"]
    assert {os.path.relpath(p, own) for p in snapshot(own) if os.path.isfile(p)} == {"sessions/left.json", "uploads/left/mix.wav"}


def test_another_file_of_the_same_name_is_not_taken_for_the_projects(old, own):
    put(own / "sessions" / "vocal_patched_5.wav", "of another project")
    result = ask("import_sessions", folder=str(old), ids=["done"], dry_run=False)
    assert "another file" in result["skipped"][0]["error"]
    assert (own / "sessions" / "vocal_patched_5.wav").read_text() == "of another project"


def test_paths_written_under_another_name_of_the_folder(old, own, tmp_path):
    """The data folder was moved, or is reached through a link (/home on this system)."""
    import main
    moved = tmp_path / "moved"
    old.rename(moved)
    link = tmp_path / "link"
    link.symlink_to(moved)
    ask("import_sessions", folder=str(link), ids=["done"], dry_run=False)
    assert main.sessions["done"]["original_audio"] == str(own / "uploads/done/mix.wav")
    assert session_import._inside(str(moved), r"C:\Users\me\AppData\uploads\done\mix.wav") == "uploads/done/mix.wav"
    assert session_import._inside(str(moved), "/x/uploads/../../etc/passwd") is None


def test_not_enough_space(old, own, monkeypatch):
    monkeypatch.setattr(session_import, "SPARE_BYTES", 10 ** 18)
    assert ask("import_sessions", folder=str(old), ids=["left"])["enough_space"] is False
    with pytest.raises(HTTPException) as error:
        ask("import_sessions", folder=str(old), ids=["left"], dry_run=False)
    assert error.value.status_code == 409


@pytest.mark.parametrize("folder", ["own", "own/sessions", "songs", "nowhere", ""])
def test_folders_that_are_refused(old, own, tmp_path, folder):
    with pytest.raises(HTTPException) as error:
        ask("list_importable_sessions", folder=str(tmp_path / folder) if folder else "")
    assert error.value.status_code == 400


def test_the_list_has_the_queues_states():
    from services.processing_queue import ACTIVE
    assert set(session_import.ACTIVE) == ACTIVE


def test_a_web_page_cannot_ask(old, own):
    import main

    class Page(Json):
        headers = {"origin": "https://example.org", "content-type": "application/json"}
    for endpoint in (main.list_importable_sessions, main.import_sessions):
        with pytest.raises(HTTPException) as error:
            asyncio.run(endpoint(Page({"folder": str(old), "ids": []})))
        assert error.value.status_code == 403
