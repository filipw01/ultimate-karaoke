#!/usr/bin/env python3
"""What differs between two versions of an UltraStar chart, as a singer or a song list would notice it: tags that are gone
or have another value, and notes. The order of the tags, line ends, a comma as decimal point, a constant shift of all
pitches by octaves and the kind of apostrophe do not count; they are named once. Exit code: 0 with exactly one other note
and nothing else, 1 otherwise.
  tools/chart-diff.py <before> <after>
  tools/chart-diff.py --all <folder before> <folder after>   counts over all charts of two folders, with examples"""

import collections
import re
import sys
from pathlib import Path


# The text begins after exactly one space
NOTE = re.compile(r"\s*([:*FRG])\s*(-?\d+)\s+(\d+)\s+(-?\d+)(?: (.*))?$")


def decode(data: bytes) -> str:
    for encoding in ("utf-8-sig", "cp1252"):
        try:
            return data.decode(encoding)
        except UnicodeDecodeError:
            pass
    return data.decode("latin-1")


def read(path: Path):
    tags, notes = {}, []
    for line in decode(path.read_bytes()).splitlines():
        if line.startswith("#"):
            name, _, value = line[1:].partition(":")
            tags.setdefault(name.strip().upper(), value.strip())
        elif note := NOTE.match(line):
            notes.append((note[1], int(note[2]), int(note[3]), int(note[4]), note[5] or ""))
        elif re.match(r"[-P]\s*-?\d", line):
            notes.append((line[0], int(line[1:].split()[0]), 0, 0, ""))
    return tags, notes


def number(value: str):
    try:
        return float(value.replace(",", "."))
    except ValueError:
        return value


def words(notes):
    return "".join(" / " if n[0] in "-P" else n[4] for n in notes).translate(str.maketrans("'`´ʼ‘‚", "’" * 6)).split()


def compare(before: Path, after: Path) -> dict:
    (old_tags, old), (new_tags, new) = read(before), read(after)
    found = {
        "lost": {k: v for k, v in old_tags.items() if k not in new_tags and v},
        "changed": {k: (v, new_tags[k]) for k, v in old_tags.items() if k in new_tags and number(v) != number(new_tags[k])},
        "added": {k: v for k, v in new_tags.items() if k not in old_tags},
        "count": (len(old), len(new)), "notes": [], "shift": 0, "words": words(old) == words(new),
    }
    if len(old) == len(new):
        shifts = [b[3] - a[3] for a, b in zip(old, new) if a[0] not in "-P"]
        shift = found["shift"] = max(set(shifts), key=shifts.count) if shifts else 0
        found["notes"] = [(a, b) for a, b in zip(old, new)
                          if (a[0], a[1], a[2], a[3] + (shift if a[0] not in "-P" else 0)) != b[:4]]
    return found


def one(before: str, after: str) -> bool:
    d = compare(Path(before), Path(after))
    for name in ("lost", "changed", "added"):
        print(f"tags {name}:".ljust(14), d[name] or "none")
    print("notes:        ", d["count"], "different:", len(d["notes"]), *(f"\n   {a} -> {b}" for a, b in d["notes"][:8]))
    print(f"all pitches moved by {d['shift']}" if d["shift"] else "pitches as before", "· words the same" if d["words"] else "· WORDS DIFFER")
    return len(d["notes"]) == 1 and d["words"] and d["count"][0] == d["count"][1] and not (d["lost"] or d["changed"] or d["added"] or d["shift"])


def every(before: str, after: str) -> bool:
    kinds = collections.defaultdict(list)
    charts = sorted(p for p in Path(before).rglob("*") if p.suffix.lower() == ".txt")
    for chart in charts:
        other = Path(after) / chart.relative_to(before)
        if not other.exists():
            kinds["THE CHART IS GONE"].append((chart.name, "")); continue
        if other.read_bytes() == chart.read_bytes():
            kinds["not written"].append((chart.name, "")); continue
        d = compare(chart, other)
        for name, value in d["lost"].items():
            kinds[f"lost #{name}"].append((chart.name, value))
        for name, value in d["changed"].items():
            small = name == "GAP" and all(isinstance(number(v), float) for v in value) and abs(number(value[0]) - number(value[1])) < 1
            kinds["#GAP in whole ms" if small else f"changed #{name}"].append((chart.name, value))
        for name, value in d["added"].items():
            kinds[f"added #{name}"].append((chart.name, value))
        if d["count"][0] != d["count"][1]:
            kinds["another number of notes and breaks"].append((chart.name, d["count"]))
        elif len(d["notes"]) != 1:
            kinds[f"{'no' if not d['notes'] else 'more than one'} note differs"].append((chart.name, d["notes"][:3]))
        if d["shift"]:
            kinds[f"all pitches moved by {d['shift']}"].append((chart.name, ""))
        if not d["words"]:
            kinds["other words"].append((chart.name, ""))
    print(f"{len(charts)} charts")
    for kind, seen in sorted(kinds.items(), key=lambda item: -len(item[1])):
        print(f"{len(seen):5}  {kind}", *(f"\n          {name}: {str(value)[:150]}" for name, value in seen[:4]))
    return not kinds


if __name__ == "__main__":
    sys.exit(0 if (every(*sys.argv[2:]) if sys.argv[1] == "--all" else one(*sys.argv[1:])) else 1)
