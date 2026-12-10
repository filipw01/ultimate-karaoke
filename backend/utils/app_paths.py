import os
import sys
from pathlib import Path


BROWSER_MODE = sys.argv[1:] == ["--browser"]
APP_ID = "com.ultrastar.creator"


def _linux_data_base() -> Path:
    """Return the app's persistent directory according to the XDG base directory spec."""
    configured = Path(os.environ.get("XDG_DATA_HOME", ""))
    return configured if configured.is_absolute() else Path.home() / ".local" / "share"


def user_data_dir() -> Path:
    """Keep installed app data across runs, and source dev data alongside the backend."""
    frozen = getattr(sys, 'frozen', False)
    if sys.platform == 'linux' and (BROWSER_MODE or frozen):
        return _linux_data_base() / APP_ID
    if frozen:
        if sys.platform == 'win32':
            return Path(os.environ.get('APPDATA', str(Path.home()))) / APP_ID
        return Path.home() / "Library" / "Application Support" / APP_ID
    return Path(__file__).resolve().parents[1]
