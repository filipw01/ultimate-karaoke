import argparse
import os
import sys
from pathlib import Path
from typing import List, Optional


DEFAULT_PORT = 8001
APP_ID = "ultimate-karaoke-engine"   # only without --data-dir, which the app always gives


def parse_options(argv: List[str]) -> argparse.Namespace:
    """main.py's options. Read here, at import time, because the data folder is needed before the app is built.

    Unknown arguments are ignored: this module is also imported by the tests and the evaluation, which have their own.
    """
    parser = argparse.ArgumentParser(add_help=False, allow_abbrev=False)
    parser.add_argument("--browser", action="store_true")
    parser.add_argument("--port", type=int, default=DEFAULT_PORT)
    parser.add_argument("--data-dir", type=Path, default=None)
    parser.add_argument("--unload-idle-minutes", type=float, default=0)   # 0: the models stay loaded
    parser.add_argument("--ask-before-downloads", action="store_true")   # services/downloads.py `asking`
    parser.add_argument("--hold-on-refusal", action="store_true")   # services/processing_queue.py `hold_on_refusal`
    return parser.parse_known_args(argv)[0]


def _is_server_start(argv0: str) -> bool:
    """Only the server itself has these options (`python main.py`, or the packaged backend)."""
    return getattr(sys, 'frozen', False) or os.path.basename(argv0) == "main.py"


OPTIONS = parse_options(sys.argv[1:] if sys.argv and _is_server_start(sys.argv[0]) else [])
BROWSER_MODE: bool = OPTIONS.browser
PORT: int = OPTIONS.port
UNLOAD_IDLE_MINUTES: float = OPTIONS.unload_idle_minutes
ASK_BEFORE_DOWNLOADS: bool = OPTIONS.ask_before_downloads
HOLD_ON_REFUSAL: bool = OPTIONS.hold_on_refusal
DATA_DIR: Optional[Path] = OPTIONS.data_dir and OPTIONS.data_dir.expanduser().resolve()


def _linux_data_base() -> Path:
    """Return the app's persistent directory according to the XDG base directory spec."""
    configured = Path(os.environ.get("XDG_DATA_HOME", ""))
    return configured if configured.is_absolute() else Path.home() / ".local" / "share"


def user_data_dir() -> Path:
    """Keep installed app data across runs, and source dev data alongside the backend. `--data-dir` overrides both."""
    if DATA_DIR is not None:
        return DATA_DIR
    frozen = getattr(sys, 'frozen', False)
    if sys.platform == 'linux' and (BROWSER_MODE or frozen):
        return _linux_data_base() / APP_ID
    if frozen:
        if sys.platform == 'win32':
            return Path(os.environ.get('APPDATA', str(Path.home()))) / APP_ID
        return Path.home() / "Library" / "Application Support" / APP_ID
    return Path(__file__).resolve().parents[1]


def debug_dir() -> Path:
    """Where the traces for debugging go: beside the code as before, or with `--data-dir` into its downloads."""
    folder = (DATA_DIR or Path(__file__).resolve().parents[1]) / "downloads"
    folder.mkdir(parents=True, exist_ok=True)
    return folder
