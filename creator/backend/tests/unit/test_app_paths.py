import sys

import pytest

from utils import app_paths


@pytest.mark.parametrize(("frozen", "browser"), [(True, False), (False, True)])
def test_linux_data_dir_uses_absolute_xdg_path(monkeypatch, tmp_path, frozen, browser):
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setattr(sys, "frozen", frozen, raising=False)
    monkeypatch.setattr(app_paths, "BROWSER_MODE", browser)
    monkeypatch.setenv("XDG_DATA_HOME", str(tmp_path))
    assert app_paths.user_data_dir() == tmp_path / "ultimate-karaoke-engine"


@pytest.mark.parametrize("configured", [None, "", "relative/data"])
def test_linux_data_dir_falls_back_to_home(monkeypatch, tmp_path, configured):
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    monkeypatch.setenv("HOME", str(tmp_path))
    if configured is None:
        monkeypatch.delenv("XDG_DATA_HOME", raising=False)
    else:
        monkeypatch.setenv("XDG_DATA_HOME", configured)
    assert app_paths.user_data_dir() == tmp_path / ".local/share/ultimate-karaoke-engine"


def test_server_options_default_to_todays_port_and_folder():
    options = app_paths.parse_options([])
    assert (options.port, options.data_dir, options.browser) == (8001, None, False)
    assert app_paths.DATA_DIR is None and app_paths.PORT == 8001


def test_server_options_choose_port_and_data_folder(monkeypatch, tmp_path):
    options = app_paths.parse_options(["--browser", "--port", "8123", "--data-dir", str(tmp_path), "--unknown"])
    assert (options.port, options.data_dir, options.browser) == (8123, tmp_path, True)
    monkeypatch.setattr(app_paths, "DATA_DIR", options.data_dir)
    assert app_paths.user_data_dir() == tmp_path


def test_only_the_server_reads_its_options():
    assert app_paths._is_server_start("/app/backend/main.py")
    assert not app_paths._is_server_start("/venv/bin/pytest")


def test_debug_files_go_to_the_data_folder_when_one_is_given(monkeypatch, tmp_path):
    from services import alignment, alignment_whisper
    beside_the_code = app_paths.Path(app_paths.__file__).resolve().parents[1] / "downloads"
    assert app_paths.debug_dir() == beside_the_code   # as before
    before = sorted(beside_the_code.iterdir()) if beside_the_code.is_dir() else None
    monkeypatch.setattr(app_paths, "DATA_DIR", tmp_path / "data")
    for frozen in (False, True):
        monkeypatch.setattr(sys, "frozen", frozen, raising=False)
        alignment._write_alignment_debug([{"syllable": "la", "start": 0, "end": 1, "confidence": 1}], "energy")
        alignment_whisper._dump_alignment_debug([], [], [], "end")
        folder = tmp_path / "data" / "downloads"
        assert {path.name for path in folder.iterdir()} == {"alignment_debug.txt", "alignment_whisper_debug_end.txt"}
        for path in folder.iterdir():
            path.unlink()
    assert (sorted(beside_the_code.iterdir()) if beside_the_code.is_dir() else None) == before


def test_main_writes_nothing_beside_the_code():
    import re
    source = (app_paths.Path(app_paths.__file__).resolve().parents[1] / "main.py").read_text(encoding="utf-8")
    assert not re.findall(r"__file__\), *['\"]downloads", source)
