import sys

import pytest

from utils import app_paths


@pytest.mark.parametrize(("frozen", "browser"), [(True, False), (False, True)])
def test_linux_data_dir_uses_absolute_xdg_path(monkeypatch, tmp_path, frozen, browser):
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setattr(sys, "frozen", frozen, raising=False)
    monkeypatch.setattr(app_paths, "BROWSER_MODE", browser)
    monkeypatch.setenv("XDG_DATA_HOME", str(tmp_path))
    assert app_paths.user_data_dir() == tmp_path / "com.ultrastar.creator"


@pytest.mark.parametrize("configured", [None, "", "relative/data"])
def test_linux_data_dir_falls_back_to_home(monkeypatch, tmp_path, configured):
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    monkeypatch.setenv("HOME", str(tmp_path))
    if configured is None:
        monkeypatch.delenv("XDG_DATA_HOME", raising=False)
    else:
        monkeypatch.setenv("XDG_DATA_HOME", configured)
    assert app_paths.user_data_dir() == tmp_path / ".local/share/com.ultrastar.creator"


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
