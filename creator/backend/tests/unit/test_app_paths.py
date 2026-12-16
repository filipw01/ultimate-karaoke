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
