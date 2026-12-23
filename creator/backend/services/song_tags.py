"""A song's tags and its draft status, kept in the chart's #TAGS header (docs/features/song-tags.md).

#TAGS is the UltraStar format's keyword list (format 1.1.0): "#TAGS:Love Songs, Movie, 80s", comma-separated. The app
keeps the draft status there too, as the reserved tag `Draft`: a chart the app generated is a draft (singable, but
possibly inaccurate) until the user marks it done. The chart stays the only place both are stored, so they travel with
the song file into the songs folder, a game that reads #TAGS, and back through an import.

Tags describe the song, so they are carried over whenever its chart is replaced (a save, a backup, a new generation,
USDB's chart). The status changes only when the user sets it, the app generates a chart (draft) or USDB's chart is
used instead (not a draft).

Twin of packages/chart/src/songTags.ts.
"""

import re

DRAFT = "Draft"

_TAGS_LINE = re.compile(r"^#TAGS:(.*)$", re.IGNORECASE | re.MULTILINE)
# Characters that don't belong in a tag: control and invisible ones (a line break would end the header)
_INVISIBLE = re.compile(r"[\u0000-\u001f\u007f-\u009f​⁠﻿]")


def is_draft(tag: str) -> bool:
    return tag.strip().casefold() == DRAFT.casefold()


def split_tags(value) -> list:
    """"Christmas, party ,, christmas" → ["Christmas", "party"]: entries trimmed, spaces inside made single, empty and
    repeated entries (ignoring case) left out. The first spelling stays."""
    tags, seen = [], set()
    for part in str(value or "").split(","):
        tag = " ".join(_INVISIBLE.sub("", part).split())
        if tag and tag.casefold() not in seen:
            seen.add(tag.casefold())
            tags.append(tag)
    return tags


def parse_tags(value) -> dict:
    """A #TAGS value as {"tags": [...], "draft": bool}; `Draft` is the status, not one of the tags."""
    entries = split_tags(value)
    return {"tags": [tag for tag in entries if not is_draft(tag)], "draft": any(map(is_draft, entries))}


def song_tags(content: str) -> dict:
    """The chart's tags and draft status, from its first #TAGS line (the one a game-ready file keeps)."""
    match = _TAGS_LINE.search(content or "")
    return parse_tags(match.group(1) if match else "")


def tags_value(tags, draft: bool) -> str:
    """The #TAGS value: `Draft` first for a draft, then the tags ("Draft, Christmas"); "" when there is nothing."""
    entries = [tag for tag in split_tags(",".join(tags or [])) if not is_draft(tag)]
    return ", ".join(([DRAFT] if draft else []) + entries)


def with_tags(content: str, tags, draft: bool) -> str:
    """The chart with `tags` and the draft status as its #TAGS header, in place of the one it has, or after its last
    header; no #TAGS line when there is nothing to list. A header that already says the same is left as it is."""
    value = tags_value(tags, draft)
    lines = content.split("\n")
    found = [i for i, line in enumerate(lines) if _TAGS_LINE.match(line)]
    if len(found) == 1 and split_tags(_TAGS_LINE.match(lines[found[0]]).group(1)) == split_tags(value) and value:
        return content
    ending = "\r" if "\r\n" in content else ""
    kept, position = [], None
    for line in lines:
        if _TAGS_LINE.match(line):
            position = len(kept) if position is None else position
        else:
            kept.append(line)
    if value:
        if position is None:
            # After the last header before the first note (or other body line)
            position = 0
            for i, line in enumerate(kept):
                if line.startswith("#"):
                    position = i + 1
                elif line.strip():
                    break
        kept.insert(position, f"#TAGS:{value}{ending}")
    return "\n".join(kept)


def update_tags(content: str, changes: dict) -> str:
    """The chart with the changes the user made: {"tags": [...]} and/or {"draft": bool}; what's left out stays.
    Raises ValueError for anything else."""
    current = song_tags(content)
    tags = changes.get("tags", current["tags"])
    draft = changes.get("draft", current["draft"])
    if not isinstance(tags, list) or not all(isinstance(tag, str) for tag in tags):
        raise ValueError("Tags must be a list of words.")
    if not isinstance(draft, bool):
        raise ValueError("Draft must be true or false.")
    return with_tags(content, tags, draft)


def carry_tags(content: str, previous, *, draft=None, merge: bool = False) -> str:
    """`content`, a new chart of the song, with the tags of `previous`, the chart it replaces (None: a first chart).
    The draft status stays `previous`'s unless `draft` is given. `merge` keeps `content`'s own tags after them (USDB's
    chart may have some)."""
    before = song_tags(previous or "")
    tags = before["tags"] + (song_tags(content)["tags"] if merge else [])
    return with_tags(content, tags, before["draft"] if draft is None else draft)


def without_draft(content: str) -> str:
    """The chart without the draft status, its tags kept: the file uploaded to USDB, where `Draft` means nothing."""
    tags = song_tags(content)
    return with_tags(content, tags["tags"], False) if tags["draft"] else content
