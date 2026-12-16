"""The chart readers against the fixtures shared with the TypeScript and Rust parsers (fixtures/charts in the repository)."""

import importlib.util
from pathlib import Path

import pytest

CHECK = Path(__file__).resolve().parents[4] / "fixtures" / "charts" / "check_python.py"


@pytest.mark.skipif(not CHECK.is_file(), reason="the engine is checked out without the shared fixtures")
def test_the_readers_agree_with_the_shared_charts():
    spec = importlib.util.spec_from_file_location("check_python", CHECK)
    check = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(check)
    assert len(list(CHECK.parent.glob("*.txt"))) > 30
    assert check.check_all() == []
