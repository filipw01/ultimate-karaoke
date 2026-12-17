#!/usr/bin/env python3
"""A DJ's phone and a guest's, for `--check-part phones`: what the pages would ask the songbook, in an evening's order.
    phone.py <the app's settings/songbook.json, for the PIN>
Started by tools/phones-check.sh. Ends with 1 and says why when an answer is not as expected."""

import gzip
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

SITE = "http://127.0.0.1:18037"
GUEST = "checkguest0001"
PIN = ""  # What the phone sends; none at first
problems: list[str] = []


def ask(path: str, sent: object = None, **headers: str):
    """The status, the headers and the body; JSON is read."""
    data = None if sent is None else json.dumps(sent).encode()
    request = urllib.request.Request(SITE + path, data, {"Content-Type": "application/json", **({"X-Pin": PIN} if PIN else {}), **headers})
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            status, got, body = answer.status, answer.headers, answer.read()
    except urllib.error.HTTPError as error:
        status, got, body = error.code, error.headers, error.read()
    if got.get("Content-Encoding") == "gzip":
        body = gzip.decompress(body)
    return status, got, json.loads(body) if body and "json" in got.get("Content-Type", "") else body


def expect(what: str, holds: bool, seen: object = "") -> None:
    print("ok  " if holds else "BAD ", what, "" if holds else seen, flush=True)
    if not holds:
        problems.append(what)


def until(what: str, look, seconds: float = 30):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            if found := look():
                return print("ok  ", what, flush=True) or found
        except (urllib.error.URLError, ConnectionError):
            pass
        time.sleep(0.2)
    print("BAD ", what, flush=True)
    sys.exit(f"gave up: {what}")


def act(action: str, **values: object) -> None:
    status, _, answer = ask("/api/dj/action", {"action": action, **values})
    expect(f"the DJ's phone: {action}", status == 200, answer)


def dj() -> dict:
    return ask(f"/api/dj/state?client={GUEST}")[2]


def guest() -> dict:
    return ask(f"/api/state?client={GUEST}")[2]


until("the songbook is open", lambda: ask("/api/state")[0] == 200, 90)
for page in ("/", "/dj", "/phone.js", "/songbook-search.js", "/api/texts?lang=pl"):
    expect(f"{page} is there", ask(page)[0] == 200)

# Without a PIN the guests are in and nobody is the DJ (D19)
DJ_ROUTES = ("/api/dj/verify-pin", f"/api/dj/state?client={GUEST}", "/api/dj/sessions", "/api/dj/sessions/1")


def dj_answers() -> set[int]:
    return {ask(path)[0] for path in DJ_ROUTES} | {ask("/api/dj/action", {"action": "session-start", "name": "Nobody's"})[0]}


expect("without a PIN the DJ's routes refuse", dj_answers() == {403}, dj_answers())
PIN = "1234"
expect("also when the phone sends one", dj_answers() == {403}, dj_answers())
PIN = ""
expect("the DJ's page has a sentence for it", b'data-t="dj.pin_required"' in ask("/dj")[2])
sentences = [ask(f"/api/texts?lang={language}")[2] for language in ("en", "pl")]
sentences = [texts.get("texts", texts).get("dj.pin_required") for texts in sentences]
expect("in both languages", all(sentences) and sentences[0] != sentences[1], sentences)
version = guest()["libraryVersion"]
ids = {row[1]: row[0] for row in ask(f"/api/library?v={version}")[2]["songs"]}
short, long = ids["Party song 35"], ids["Party song 01"]
of_short, of_long = (urllib.parse.urlencode({"id": song}) for song in (short, long))

# The window turns the PIN on when it sees this
asked = ask("/api/request", {"songId": long, "guest": "Ewa", "client": GUEST})
expect("a guest asks for a song without a PIN", asked[0] == 200, asked)
until("the PIN is on", lambda: ask("/api/state")[0] == 401)
expect("the DJ's routes ask for it", dj_answers() == {401}, dj_answers())
expect("the DJ's page still opens, to ask for it", ask("/dj")[0] == 200)


def kept_pin() -> str:
    with open(sys.argv[1], encoding="utf-8") as file:
        kept = json.load(file)
    return kept["pin"] if kept["pinEnabled"] else ""


right = until("the app has kept it", kept_pin)
PIN = "0000" if right != "0000" else "1111"
expect("a wrong one is not enough", dj_answers() == {401}, dj_answers())
PIN = right
expect("the right one is", ask("/api/dj/verify-pin")[0] == 200)

status, headers, clip = ask(f"/api/preview?{of_long}")
expect("a preview of a song", status == 200 and headers["Content-Type"] == "audio/mpeg" and len(clip) > 1000, (status, clip[:200]))
expect("none of a song without audio", ask("/api/preview?" + urllib.parse.urlencode({"id": ids["No audio here"]}))[0] == 404)
status, headers, part = ask(f"/api/audio?{of_long}&player={GUEST}", Range="bytes=0-99")
expect("a part of the whole song", status == 206 and len(part) == 100, (status, dict(headers)))

expect("nothing to rate yet", guest()["rating"] is None)
expect("a session that is not there can't be ended", ask("/api/dj/action", {"action": "session-end"})[0] == 409)
act("session-start", name="From the phone")
expect("it is open", (dj()["session"] or {}).get("name") == "From the phone", dj()["session"])
act("singer-name", playerId=1, name=" Ola ")

act("load", songId=short)
until("it can be played", lambda: dj()["canPlay"])
act("play")
until("it was sung to its end", lambda: dj()["playback"] == "score", 40)
card = until("the guest may rate it", lambda: guest()["rating"])
expect("that song", card["songId"] == short and card["liked"] is None, card)
stars = {"songId": short, "client": GUEST}
expect("the first stars", ask("/api/rate", {**stars, "liked": 5})[0] == 200)
expect("the second ones beside them", ask("/api/rate", {**stars, "accuracy": 3})[0] == 200)
expect("no six stars", ask("/api/rate", {**stars, "liked": 6})[0] == 400)
rating = ask(f"/api/rating?{of_short}")[2]
expect("one phone rated it", rating["count"] == 1 and rating["liked"] == 5, rating)
expect("the phone keeps its stars", (dj()["rating"]["liked"], dj()["rating"]["accuracy"]) == (5, 3), dj()["rating"])

act("session-end")
past = ask("/api/dj/sessions")[2]["sessions"]
expect("the session has its song", past[0]["name"] == "From the phone" and past[0]["songs"] == 1 and past[0]["endedAt"], past)
summary = ask(f"/api/dj/sessions/{past[0]['id']}")[2]
expect("so has its summary", [song["title"] for song in summary["songs"]] == ["Party song 35"], summary)
expect("there is no session 999", ask("/api/dj/sessions/999")[0] == 404)

act("load", songId=long)
until("the next one can be played", lambda: dj()["canPlay"] and dj()["title"] == "Party song 01")
act("play")
until("it plays", lambda: dj()["playback"] == "playing")
expect("the last song can't be rated any more", ask("/api/rate", {**stars, "liked": 1})[0] == 409)
act("stop")
sys.exit(f"{len(problems)} problems" if problems else 0)
