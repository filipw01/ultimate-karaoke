#!/usr/bin/env python3
"""Orders of phones in the real app over the real queue, with a YouTube that refuses (fake-engine) and short waits.
Started by sofa-check.sh <app> <folder> making: making_check.py <address> <the engine's data folder> <seconds of each wait>"""

import sys
sys.dont_write_bytecode = True
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "crates/uk-songbook/tools"))
from phone_check import Check, wait_for

from types import SimpleNamespace

base, folder, wait = sys.argv[1], Path(sys.argv[2]), float(sys.argv[3])
check = Check(SimpleNamespace(base=base, strict=False, no_skips=True, language=None, voice_command=None))
client = "0123456789abcdef"


def order(query, words=None):
    video = check.api("make", action="search", query=query)[0]
    return check.api("make", action="start", source=video["source"], client=client, words=words)["id"]


def status(job):
    return check.api("make", action="status", id=job)


def until(job, step, seconds=45):
    wait_for(f"{step} instead of {status(job)}", lambda: status(job)["step"] == step, seconds)
    return status(job)


def asked():
    lines = [line.split(" ", 1) for line in (folder / "fake-asked.txt").read_text().splitlines()]
    return [(float(at), title) for at, title in lines]


check.api("singers", action="join", client=client, name="Ania")
for name in ("Ben", "Cyd"):
    check.api("singers", action="add", name=name)
first, second = order("blocked 2 times"), order("Patience")
waits = until(first, "waiting")
assert 0 < waits["waitSec"] <= wait and status(second)["step"] == "waiting", waits
# Everybody sings, until somebody says otherwise while the song waits; who gets another name or leaves is followed
assert [one["name"] for one in status(first)["singers"]] == ["Ania", "Ben", "Cyd"], status(first)
check.api("make", action="singers", id=first, singers=[{"name": "Cyd"}, {"name": "Ben"}])
check.api("singers", action="rename", name="Ben", new="Benek")
check.api("singers", action="remove", name="Cyd")
third = order("Stopped")
assert status(third)["step"] == "waiting"
assert check.api("make", action="stop", id=third)["step"] == "stopped"
until(first, "queued")
until(second, "queued")
times, titles = zip(*asked())
assert titles == ("blocked 2 times 1",) * 3 + ("Patience 1",), titles
assert all(b - a >= wait for a, b in zip(times[:2], times[1:3])), times
assert [row["title"] for row in check.queue()] == ["blocked 2 times 1", "Patience 1"], check.queue()
sung = [[one["name"] for one in check.api("controls")["singers"][row["id"]]] for row in check.queue()]
assert sung == [["Benek"], ["Ania", "Benek"]], sung
print("the line waits for YouTube, one order asks again, and the singers chosen meanwhile sing", flush=True)

private, silent = order("private"), order("fails at lyrics")
failure = until(private, "failed")["failure"]
assert failure["reason"] == "private" and not failure["retry"], failure
failure = until(silent, "failed")["failure"]
assert failure["reason"] == "no_words" and failure["retry"], failure
check.api("make", action="retry", id=silent, words="La la la\nLa la la la")
until(silent, "queued")
assert [title for _, title in asked()].count("fails at lyrics 1") == 1, "pasted words need no other download"
print("a private video says so, and pasted words finish a song", flush=True)

unknown = order("fails at separate")
failure = until(unknown, "failed")["failure"]
assert (failure["reason"], failure["said"]) == ("other", "The separation ran out of memory."), failure
check.api("make", action="retry", id=unknown)
until(unknown, "queued")
print("another reason comes in the engine's words, and another try works", flush=True)
