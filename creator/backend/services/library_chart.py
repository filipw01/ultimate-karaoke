"""Saving a library song into the chart file it was opened from.

The file belongs to the user: tags this app doesn't know, tags whose file is missing, the way numbers and words are
written, its encoding and line ends are theirs. So the file is the starting point of every save, and only what the app
has otherwise is replaced in it: a tag when its value differs from what opening the file gives, a note line when it
isn't the same note. Before the app writes over a version it didn't write itself, that version is kept
(`keep_original`). Songs the app made itself are written as a whole (services/song_autosave.py).
"""

import codecs
import hashlib
import json
import re
import time
from difflib import SequenceMatcher
from pathlib import Path

from services.duet import DUET_HEADERS, is_duet, singer_names, track_marker
from services.song_export import export_file
from services.song_library import decode_chart
from services.song_metadata import FIELDS
from services.song_tags import parse_tags
from services.ultrastar import (USDB_KNOWN_HEADERS, clean_syllable, parse_language_header, strip_added_hyphens,
                                to_absolute_beats, to_midi_pitches, video_assets_from_headers, MIDI_C4)
from services.youtube import video_id

_HEADER = re.compile(r"^#([^:]+):(.*)$")
_NOTE = re.compile(r"^\s*(F:|R:|[:*RGF])\s+(-?\d+)\s+(\d+)\s+(-?\d+)(?: (.*))?$")
_BREAK = re.compile(r"^\s*-\s*(-?\d+)(?:\s+-?\d+)?\s*$")
_LINE = re.compile(r"([^\r\n]*)(\r\n|\r|\n|$)")
_MEDLEY = {"MEDLEYSTARTBEAT", "MEDLEYENDBEAT"}
_DUET = DUET_HEADERS - {"P3", "DUETSINGERP3"}
# Written by the save from the session's files and song options, not from the chart's text
_MEDIA = {"MP3", "AUDIO", "VOCALS", "INSTRUMENTAL", "COVER", "BACKGROUND", "VIDEO", "VIDEOGAP"}


def _c1(error):
    """The five bytes cp1252 doesn't define as control characters, and back, so that no byte is lost."""
    part = error.object[error.start:error.end]
    if isinstance(error, UnicodeDecodeError):
        return "".join(map(chr, part)), error.end
    if all(0x80 <= ord(char) < 0xa0 for char in part):
        return bytes(map(ord, part)), error.end
    raise error


codecs.register_error("cp1252-c1", _c1)


def _encoding(data: bytes) -> tuple:
    """(encoding, error handler, byte order mark) that give back the same bytes, as `decode_chart` chooses them."""
    for mark, encoding in ((codecs.BOM_UTF8, "utf-8"), (codecs.BOM_UTF16_LE, "utf-16-le"), (codecs.BOM_UTF16_BE, "utf-16-be")):
        if data.startswith(mark):
            candidates = [(encoding, "strict", mark)]
            break
    else:
        candidates = [(encoding, "strict", b"") for encoding in ("utf-16-le", "utf-16-be", "utf-8")]
    text = decode_chart(data).lstrip("﻿")
    for encoding, errors, mark in [*candidates, ("cp1252", "cp1252-c1", b"")]:
        try:
            own = data[len(mark):].decode(encoding, errors)
        except UnicodeDecodeError:
            continue
        if own.encode(encoding, errors) == data[len(mark):] and len(own) == len(text) and \
                all(a == b or b == "�" for a, b in zip(own, text)):
            return encoding, errors, mark
    return "utf-8", "strict", b""


def _lines(text: str) -> list:
    """[[text, line end], ...]; only real line ends count, not the other characters `splitlines` splits at."""
    return [[m.group(1), m.group(2)] for m in _LINE.finditer(text) if m.group(0)]


def _headers(lines) -> dict:
    """The tags as an import reads them: the last one of a key counts."""
    headers = {}
    for line in lines:
        if line.strip() == "E":
            break
        m = re.match(r"#(\w+):(.*)", line.strip())
        if m:
            headers[m.group(1).upper()] = m.group(2).strip()
    return headers


def _number(value):
    try:
        return float(str(value or "").replace(",", "."))
    except ValueError:
        return None


def _meaning(key: str, headers: dict):
    """What the app takes a tag for. Two values with the same meaning are the same value: "110,965" is the 110.97 the app
    writes, and a missing title the "Unknown Song" it shows."""
    value = clean_syllable(headers.get(key) or "").strip()
    number = _number(value)
    if key == "BPM":
        return None if number is None else float(f"{number:.2f}")
    if key == "GAP":
        return int(number or 0)
    if key == "VIDEOGAP":
        return number or 0.0
    if key == "LANGUAGE":
        first, second = parse_language_header(value)
        return first or "en", second
    if key == "TAGS":
        tags = parse_tags(value)
        return tags["tags"], tags["draft"]
    if key == "YOUTUBE":
        link = video_assets_from_headers(headers).get("youtube_url") or ""
        return video_id(link) or link
    if key in _DUET:
        return singer_names(headers)[f"p{key[-1]}"]
    if not value:
        return {"TITLE": "Unknown Song", "ARTIST": "Unknown Artist"}.get(key, "")
    return value if number is None else number


def _changed_tags(old: dict, new: dict, duets: tuple, removed: set) -> dict:
    """{tag: new value, or None to remove it} for what the chart's text in the app says otherwise than the file."""
    changes = {}
    for key, value in new.items():
        if key in _MEDIA or key == "RELATIVE" or (key not in old and key not in USDB_KNOWN_HEADERS):
            continue   # the editor's own tags (a metronome) don't belong in the file
        if key in _DUET and duets == (True, True) and key not in old and _meaning(key, old) == _meaning(key, new):
            continue
        if not (key in _DUET and duets[0] != duets[1]) and _meaning(key, old) == _meaning(key, new):
            continue
        changes[key] = value or None
    for key in old.keys() - new.keys():
        kept_by_session = key in FIELDS or key in {"TAGS", "YOUTUBE"}   # the app always has these: missing means cleared
        other_grid = key in _MEDLEY and _meaning("BPM", old) != _meaning("BPM", new)   # its beats are other moments now
        if key in removed or other_grid or (kept_by_session and _meaning(key, old) != _meaning(key, new)) \
                or (key in _DUET and duets == (True, False)):
            changes[key] = None
    return changes


def removed_tags(before: str, after: str, already=()) -> list:
    """The tags the user has taken out of the chart in the editor, with those removed `already`. A tag the editor can't
    hold (a duet's medley, a #START it can't read) wasn't removed by anybody."""
    old, new = _headers(before.split("\n")), _headers(after.split("\n"))
    gone = {key for key in old.keys() - new.keys() if key not in _DUET and key not in _MEDIA
            and not (key in _MEDLEY and is_duet(after)) and not (key in {"START", "END"} and not (_number(old[key]) or 0) > 0)}
    return sorted((gone | set(already)) - new.keys())


def _keys(lines) -> list:
    """What each line of notes is in the app, None for lines it doesn't know. Equal keys are the same note."""
    notes = [_NOTE.match(line) for line in lines]
    keys, singer = [], None
    for i, (line, note) in enumerate(zip(lines, notes)):
        marker = track_marker(line)
        rest = _BREAK.match(line)
        if marker is not None:
            singer = marker
            keys.append(("P", marker))
        elif note:
            kind = "R" if note.group(1) in ("F:", "R:") else note.group(1)
            text = re.sub("['`´ʼ‘‚]", "’", clean_syllable(note.group(5) or ""))
            after = notes[i + 1] if i + 1 < len(notes) else None
            ends_word = not after or text.endswith(" ") or clean_syllable(after.group(5) or "").startswith(" ")
            keys.append((singer, kind, *(int(note.group(n)) for n in (2, 3, 4)), text.strip(), ends_word))
        elif rest:
            keys.append((singer, "-", int(rest.group(1))))
        else:
            keys.append(None)
    return keys


def _body(old: list, old_app: list, new: list, render) -> list:
    """The note lines of `new`, each as it stands in the file if it is the same note. `old` are the file's lines, `old_app`
    the same ones as the app reads them. Lines the app doesn't know stay where they are."""
    known = [i for i, key in enumerate(_keys(old_app)) if key is not None]
    old_keys = [key for key in _keys(old_app) if key is not None]
    new_keys = _keys(new)
    new = [line for line, key in zip(new, new_keys) if key is not None]
    new_keys = [key for key in new_keys if key is not None]
    known_set, out, done = set(known), [], 0   # out: [text, line end, whether a word ends here (None: not a note)]

    def unknown_before(position):
        nonlocal done
        out.extend([*old[i], None] for i in range(done, position) if i not in known_set)
        done = max(done, position + 1)

    def ends_word(key):
        return key[-1] if len(key) == 7 else None
    for action, a, b, c, d in SequenceMatcher(None, old_keys, new_keys, autojunk=False).get_opcodes():
        if action == "equal":
            for i, key in zip(known[a:b], new_keys[c:d]):
                unknown_before(i)
                out.append([*old[i], ends_word(key)])
        else:
            for i in known[a:b]:
                unknown_before(i)
            out.extend([render(line), None, ends_word(key)] for line, key in zip(new[c:d], new_keys[c:d]))
    unknown_before(len(old))
    for before, line in zip(out, out[1:]):
        # The space between two words is at the end of the one or the start of the other; the two lines may come from
        # different hands
        if before[2] is None or line[2] is None or (before[1] is not None and line[1] is not None):
            continue
        ended, started = before[0].endswith(" "), (_NOTE.match(line[0]).group(5) or "").startswith(" ")
        if before[2] and not ended and not started:
            before[0] += " "
        elif started and (ended or not before[2]):
            at = _NOTE.match(line[0]).start(5)
            line[0] = line[0][:at] + line[0][at:].lstrip(" ")
        if not before[2]:
            before[0] = before[0].rstrip(" ")
    return [line[:2] for line in out]


def update_chart(data: bytes, content: str, media: dict, removed=()) -> bytes:
    """The chart file `data` with what the app's chart `content` says otherwise. `media`: {tag: file name or value, None to
    remove it}, tags that aren't in it stay. `removed`: tags the user took out (`removed_tags`)."""
    encoding, errors, mark = _encoding(data)
    text = data[len(mark):].decode(encoding, errors)
    content = content.replace("\r\n", "\n").replace("\r", "\n")
    read = decode_chart(data).lstrip("﻿")
    changes = dict(media)
    if "RELATIVE" not in _headers(content.split("\n")):   # the app counts beats from the start of the song
        absolute = to_absolute_beats(text)
        if absolute != text:
            text, read, changes["RELATIVE"] = absolute, to_absolute_beats(read), None
    lines = _lines(text)
    ends = [end for _, end in lines if end]
    line_end = max(("\r\n", "\n", "\r"), key=ends.count) if ends else "\r\n"
    app_lines = [line for line, _ in _lines(read)]
    joined, shifted = to_midi_pitches(strip_added_hyphens("\n".join(app_lines), keep_tildes=True))
    relative_pitches = shifted or not any(map(_NOTE.match, app_lines))   # as the file has them; the format's way for a new one
    app_lines = joined.split("\n")
    new_lines = to_midi_pitches(content)[0].split("\n")

    old_headers, new_headers = _headers(app_lines), _headers(new_lines)
    duets = is_duet("\n".join(app_lines)), is_duet(content)
    changes = {**_changed_tags(old_headers, new_headers, duets, set(removed)), **changes}

    def end_of(song):
        return next((i for i, line in enumerate(song) if re.match(r"^\s*E\s*$", line)), len(song))

    first = next((i for i, key in enumerate(_keys(app_lines)) if key is not None), end_of(app_lines))
    head, tags_end = [], 0
    for line in lines[:first]:
        m = _HEADER.match(line[0].strip())
        key = m.group(1).strip().upper() if m else None
        if key in changes:
            if changes[key] is None:
                continue
            line = [f"#{m.group(1)}:{changes[key]}", line[1]]
        head.append(line)
        tags_end = len(head) if m else tags_end
    present = {m.group(1).strip().upper() for m in (_HEADER.match(line.strip()) for line, _ in head) if m}
    head[tags_end:tags_end] = [[f"#{key}:{value}", line_end] for key, value in changes.items()
                               if value is not None and key not in present]

    def render(line):
        m = _NOTE.match(line)
        if not m:
            return line.rstrip()
        pitch = int(m.group(4)) - (MIDI_C4 if relative_pitches else 0)
        return f"{m.group(1)} {m.group(2)} {m.group(3)} {pitch} {clean_syllable(m.group(5) or '')}"

    stop = end_of(app_lines)
    new_first = next((i for i, key in enumerate(_keys(new_lines)) if key is not None), 0)
    body = _body(lines[first:stop], app_lines[first:stop], new_lines[new_first:end_of(new_lines)], render)
    out = [*head, *body, *(lines[stop:] or [["E", line_end]])]
    last = len(out) - 1
    result = "".join(line + (end or (line_end if end is None or i < last else "")) for i, (line, end) in enumerate(out))
    try:
        return mark + result.encode(encoding, errors)
    except UnicodeEncodeError:   # a new word the file's old encoding has no letters for
        if "ENCODING" in old_headers:
            result = re.sub(r"(?im)^(#ENCODING:)[^\r\n]*", r"\1UTF8", result)
        return codecs.BOM_UTF8 + result.encode("utf-8", "replace")


def tag_values(data: bytes) -> dict:
    """The tags of a chart file, keys in upper case."""
    return _headers(line for line, _ in _lines(decode_chart(data).lstrip("﻿")))


def fingerprint(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def keep_original(folder, chart, data: bytes) -> str:
    """Keep a chart file as it is now, once per content, and note in `index.jsonl` where it was. Returns its path. The
    copies outlive the project: they are small, and the only way back."""
    folder, chart = Path(folder), Path(chart)
    folder.mkdir(parents=True, exist_ok=True)
    copy = folder / f"{chart.stem[:120]} {fingerprint(data)[:12]}.txt"
    if not copy.is_file() or copy.read_bytes() != data:
        export_file(str(copy), data)
    with open(folder / "index.jsonl", "a", encoding="utf-8") as index:
        index.write(json.dumps({"copy": copy.name, "chart": str(chart), "time": round(time.time())}, ensure_ascii=False) + "\n")
    return str(copy)


def originals_of(folder, chart) -> list:
    """The kept copies of a chart file, newest first: {"copy": name, "time": when it was kept first, "bytes", "current":
    whether the file is this version now}. The last one is the file as the app first found it."""
    folder, chart, rows = Path(folder), Path(chart), {}
    try:
        lines = (folder / "index.jsonl").read_text(encoding="utf-8").splitlines()
    except OSError:
        return []
    now = chart.read_bytes() if chart.is_file() else None
    for line in lines:
        try:
            entry = json.loads(line)
            name, time_kept = entry["copy"], entry["time"]
        except (ValueError, KeyError, TypeError):
            continue
        copy = folder / name
        if entry.get("chart") == str(chart) and Path(name).name == name and name not in rows and copy.is_file():
            rows[name] = {"copy": name, "time": time_kept, "bytes": copy.stat().st_size, "current": copy.read_bytes() == now}
    return list(reversed(rows.values()))


def restore_original(folder, chart, copy: str) -> bytes:
    """Put a kept copy back in place of the chart file, which is kept as another copy first. Returns the file's bytes."""
    if copy not in {row["copy"] for row in originals_of(folder, chart)}:
        raise FileNotFoundError("This version of the chart isn't there any more.")
    data, now = (Path(folder) / copy).read_bytes(), Path(chart).read_bytes()
    if data != now:
        keep_original(folder, chart, now)
        export_file(str(chart), data)
    return data
