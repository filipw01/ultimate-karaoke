"""Find a song's chart on USDB (usdb.animux.de), the UltraStar song database.

When a processed song is first opened in the editor, the app searches USDB for the same artist and title and offers
to use a chart found there instead of the generated one. USDB only lists and serves charts to logged-in users, so
this needs the user's USDB account (Settings).

The site has no API: the song list and the chart are HTML pages, parsed here.
"""

import html
import http.cookiejar
import json
import os
import re
import urllib.error
import urllib.parse
import urllib.request
from difflib import SequenceMatcher
from pathlib import Path
from typing import List, Optional

from services.lyrics_search import base_title, normalize

BASE_URL = "https://usdb.animux.de/"
USER_AGENT = "UltimateKaraoke (https://github.com/filipw01/ultimate-karaoke)"
TIMEOUT_SEC = 15
SEARCH_LIMIT = 50

# USDB's answers (the site's messages are in English whatever its language setting).
NOT_LOGGED_IN = "You are not logged in"
LOGIN_INVALID = "Login or Password invalid"

# The same bar as lyrics search: the artist about right ("Freak Power" vs "Freakpower"), the title the same once
# version noise ("(Remastered)", "- Live") is gone.
MIN_ARTIST_SIMILARITY = 0.75
MIN_TITLE_SIMILARITY = 0.9
MAX_MATCHES = 5

_ROW = re.compile(r'<tr\b[^>]*\bclass="list_tr\d"[^>]*\bdata-songid="(\d+)"[^>]*>(.*?)</tr>', re.S | re.I)
_CELL = re.compile(r"<td\b[^>]*>(.*?)</td>", re.S | re.I)
_TAG = re.compile(r"<[^>]+>")
_TEXTAREA = re.compile(r"<textarea\b[^>]*>(.*?)</textarea>", re.S | re.I)
# The list's columns: sample, cover, artist, title, genre, year, edition, golden notes, language, creator, rating, views
_COLUMNS = ("sample", "cover", "artist", "title", "genre", "year", "edition", "golden_notes", "language", "creator",
            "rating", "views")


class UsdbError(Exception):
    """USDB couldn't be reached or answered something unexpected."""


class UsdbLoginError(UsdbError):
    """No USDB account is set, or USDB refused it."""


def _text(cell: str) -> str:
    return " ".join(html.unescape(_TAG.sub(" ", cell)).split())


def _number(text: str) -> int:
    digits = re.sub(r"\D", "", text)
    return int(digits) if digits else 0


def parse_song_list(page: str) -> List[dict]:
    """The songs in a USDB song list page: id, artist, title, edition, language, creator, golden notes, views."""
    songs = []
    for song_id, row in _ROW.findall(page):
        cells = _CELL.findall(row)
        if len(cells) < len(_COLUMNS):
            continue
        values = dict(zip(_COLUMNS, cells))
        songs.append({
            "id": int(song_id),
            "artist": _text(values["artist"]),
            "title": _text(values["title"]),
            "edition": _text(values["edition"]),
            "language": _text(values["language"]),
            "creator": _text(values["creator"]),
            "year": _text(values["year"]),
            "golden_notes": _text(values["golden_notes"]).lower() in {"yes", "ja", "oui"},
            "views": _number(_text(values["views"])),
            "url": f"{BASE_URL}?link=detail&id={song_id}",
        })
    return songs


def parse_chart_page(page: str) -> str:
    """The chart (.txt) on USDB's "gettxt" page, which shows it in a text box."""
    match = _TEXTAREA.search(page)
    if not match:
        raise UsdbError("USDB's chart page has no chart.")
    return html.unescape(match.group(1)).replace("\r\n", "\n").replace("\r", "\n")


# Guests in the artist ("Artist feat. Guest", "Artist & Guest"): USDB often lists only the main artist.
_GUESTS = re.compile(r"\s+(?:feat\.?|ft\.?|featuring|with|&|and|x|,)\s+.*$|,.*$", re.I)


def main_artist(artist: str) -> str:
    return _GUESTS.sub("", (artist or "").strip()) or (artist or "").strip()


def _artist_similarity(listed: str, wanted: str) -> float:
    return max(SequenceMatcher(None, normalize(listed), normalize(wanted)).ratio(),
               SequenceMatcher(None, normalize(main_artist(listed)), normalize(main_artist(wanted))).ratio())


def _is_duet(song: dict) -> bool:
    return "[duet]" in song["title"].lower()


def rank_matches(songs: List[dict], artist: str, title: str, duet: bool = False) -> List[dict]:
    """The listed songs that are this artist's song, best first: same artist and title, a duet only for a duet, then
    the most viewed. Each gets a `score` (0–1) from the artist and title similarity."""
    wanted_artist, wanted_title = normalize(artist), base_title(title)
    if not wanted_artist or not wanted_title:
        return []
    full_title = normalize(title)
    matches = []
    for song in songs:
        song_title = base_title(re.sub(r"\[duet\]", " ", song["title"], flags=re.I))
        artist_score = _artist_similarity(song["artist"], artist)
        title_score = SequenceMatcher(None, song_title, wanted_title).ratio()
        if artist_score < MIN_ARTIST_SIMILARITY or title_score < MIN_TITLE_SIMILARITY:
            continue
        matches.append({**song, "score": round((artist_score + title_score) / 2, 3),
                        "_rank": (_is_duet(song) != duet, -round(artist_score, 2), -round(title_score, 2),
                                  normalize(song["title"]) != full_title, -song["views"])})
    matches.sort(key=lambda song: song["_rank"])
    return [{key: value for key, value in song.items() if key != "_rank"} for song in matches[:MAX_MATCHES]]


def search_title(title: str) -> str:
    """The title as typed into USDB's search: without version noise, which USDB's titles rarely have."""
    cleaned = " ".join(re.sub(r"[(\[].*?[)\]]|\s+-\s+.*$", " ", title or "").split())
    return cleaned or (title or "").strip()


def search_pattern(text: str) -> str:
    """Words joined by USDB's wildcard `%`: its search matches the typed text literally, so "Honey, Honey" misses
    "Honey Honey", and "Don't" misses "Don’t"."""
    words = re.findall(r"\w+", text or "")
    return "%".join(words) if words else (text or "").strip()


# ── The account ──────────────────────────────────────────────────────────────

def read_account(path) -> dict:
    """The stored USDB login: {"username", "password"}, empty when none is set."""
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
        return {"username": str(data.get("username") or ""), "password": str(data.get("password") or "")}
    except (OSError, ValueError, TypeError, AttributeError):
        return {"username": "", "password": ""}


def is_signed_out(path) -> bool:
    """Whether the user signed out here: then the app doesn't lend its own login again by itself."""
    try:
        return json.loads(Path(path).read_text(encoding="utf-8")).get("signed_out") is True
    except (OSError, ValueError, AttributeError):
        return False


def write_account(path, username: str, password: str) -> None:
    """Store the login readable only by the user, or forget it when the username is empty."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(".tmp")
    descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(descriptor, "w", encoding="utf-8") as file:
        json.dump({"username": username, "password": password} if username else {"signed_out": True}, file)
    os.replace(temporary, path)


# ── The site ─────────────────────────────────────────────────────────────────

class UsdbClient:
    """A USDB session: logs in on the first request that needs it, and again when the login has expired."""

    def __init__(self, username: str, password: str, opener=None):
        self.username = username
        self.password = password
        self.opener = opener or urllib.request.build_opener(
            urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
        self.logged_in = False

    def _request(self, params: Optional[dict] = None, data: Optional[dict] = None) -> str:
        url = BASE_URL + "index.php" + (f"?{urllib.parse.urlencode(params)}" if params else "")
        body = urllib.parse.urlencode(data).encode() if data is not None else None
        request = urllib.request.Request(url, data=body, headers={
            "User-Agent": USER_AGENT, "Content-Type": "application/x-www-form-urlencoded"})
        try:
            with self.opener.open(request, timeout=TIMEOUT_SEC) as response:
                return response.read().decode("utf-8", errors="replace")
        except (urllib.error.URLError, OSError) as error:
            raise UsdbError(f"Couldn't reach USDB: {getattr(error, 'reason', error)}") from error

    def login(self) -> None:
        if not self.username or not self.password:
            raise UsdbLoginError("Add your USDB account in Settings to look songs up on USDB.")
        page = self._request(data={"user": self.username, "pass": self.password, "login": "Login"})
        if LOGIN_INVALID in page:
            raise UsdbLoginError("USDB didn't accept the username or password.")
        self.logged_in = True

    def _page(self, params: dict, data: dict) -> str:
        if not self.logged_in:
            self.login()
        page = self._request(params, data)
        if NOT_LOGGED_IN in page:   # the login expired
            self.login()
            page = self._request(params, data)
            if NOT_LOGGED_IN in page:
                raise UsdbLoginError("USDB didn't keep the login.")
        return page

    def search(self, artist: str = "", title: str = "") -> List[dict]:
        page = self._page({"link": "list"}, {
            "interpret": artist, "title": title, "details": "1", "order": "views", "ud": "desc",
            "limit": str(SEARCH_LIMIT), "start": "0"})
        return parse_song_list(page)

    def chart(self, song_id: int) -> str:
        return parse_chart_page(self._page({"link": "gettxt", "id": str(int(song_id))}, {"wd": "1"}))


def find_matches(client: UsdbClient, artist: str, title: str, duet: bool = False) -> List[dict]:
    """USDB's charts of this song, best first. Searches by the main artist and the title, ignoring punctuation; when
    USDB spells the artist differently, by the title alone."""
    wanted = search_pattern(search_title(title))
    matches = rank_matches(client.search(artist=search_pattern(main_artist(artist)), title=wanted), artist, title, duet)
    if not matches:
        matches = rank_matches(client.search(title=wanted), artist, title, duet)
    return matches
