#!/usr/bin/env python3
"""A server with USDB's pages and invented songs, for checks: nothing in this repository's tests asks the real site.

    tools/fake-usdb/main.py [--port 8033] [--songs 28000] [--page-ms 5]

Log in with any name and the password "sesame"; every other password is refused. Its songs:
  - #7n (each seventh) is a duet; #100 has no YouTube link; the text of #101 was deleted.
  - Once somebody has read the whole list, three songs are new: the next sync finds them.
The session expires every 150 pages, as on the real site. `GET /fake/offline/<seconds>` cuts every connection for that
long; `GET /fake/log` tells what was asked.
"""

import argparse
import json
import random
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

PASSWORD = "sesame"
EXPIRES_AFTER = 150
WORDS = "Amber Baltic Cinder Delta Ember Fjord Glimmer Harbour Island Juniper Kestrel Lantern Meadow Nocturne Orchid Pebble".split()
LANGUAGES = ["English", "English", "English", "German", "French", "Polish", "Spanish", "Italian", "Japanese"]
GENRES = ["Pop", "Rock", "Schlager", "Metal", "Musical", ""]
NOT_LOGGED_IN = "<html><body>You are not logged in. Login to use this function.</body></html>"

options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
options.add_argument("--port", type=int, default=8033)
options.add_argument("--songs", type=int, default=28_000)
options.add_argument("--page-ms", type=float, default=5, help="how long a page of the list takes")
options = options.parse_args()


def invented(number: int) -> dict:
    chance = random.Random(number)
    words = lambda count: " ".join(chance.choice(WORDS) for _ in range(count))
    return {
        "id": number, "changed": 1_500_000_000 + number, "artist": f"Invented {words(1)} {number % 900}", "title": f"{words(2)} {number}",
        "genre": chance.choice(GENRES), "year": chance.randint(1960, 2025), "language": chance.choice(LANGUAGES),
        "golden": chance.choice(["Yes", "No"]), "views": f"{chance.choice([7, 60, 180, 700, 2400]):,}",
    }


SONGS = [invented(number) for number in range(1, options.songs + 1)]
NEW = [invented(options.songs + number) | {"title": f"Brand new {number}", "changed": 1_700_000_000 + number} for number in (1, 2, 3)]
state = {"session": 0, "pages": 0, "list_read": False, "offline_until": 0.0}
asked: dict[str, int] = {}


def row(song: dict) -> str:
    cells = ["", f'<img src="data/cover/{song["id"]}.jpg">', song["artist"], song["title"], song["genre"], song["year"], "", song["golden"],
             song["language"], "invented", "", song["views"]]
    return f'<tr data-songid="{song["id"]}" data-lastchange="{song["changed"]}">' + "".join(f"<td>{cell}</td>" for cell in cells) + "</tr>"


def song_list(form: dict) -> str:
    start, limit = int(form["start"]), int(form["limit"])
    songs = SONGS + NEW if state["list_read"] else SONGS
    if form["order"] == "lastchange":
        songs = songs[::-1]
    page = songs[start:start + limit]
    if form["order"] == "id" and len(page) < limit:
        state["list_read"] = True
    time.sleep(options.page_ms / 1000)
    return f"<html><body><table>{''.join(map(row, page))}</table></body></html>"


def song_text(number: int) -> str:
    song = next((song for song in SONGS[number - 1:number] + NEW if song["id"] == number), None)
    if song is None or number == 101:
        return "<html><body>This song does not exist.</body></html>"
    video = "#VIDEO:co=invented.jpg" if number == 100 else f"#VIDEO:v=invented{number % 1000:03}"
    notes = ": 0 4 5 One \n: 6 4 7 two\n- 14\n: 16 4 5 Three \n* 22 6 3 four"
    if number % 7 == 0:
        notes = f"P1\n{notes}\nP2\n: 0 4 9 La \n: 6 4 9 la"
    voices = "#P1:Ada\n#P2:Ben\n" if number % 7 == 0 else ""
    text = (f"#ARTIST:{song['artist']}\n#TITLE:{song['title']}\n#LANGUAGE:{song['language']}\n#YEAR:{song['year']}\n{voices}"
            f"{video}\n#BPM:240\n#GAP:500\n{notes}\nE")
    return f"<html><body><form><textarea>{text}</textarea></form></body></html>"


class Pages(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def is_offline(self) -> bool:
        if time.monotonic() >= state["offline_until"]:
            return False
        self.close_connection = True
        return True

    def answer(self, page: str, cookie: str | None = None) -> None:
        body = page.encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        if cookie:
            self.send_header("Set-Cookie", f"PHPSESSID={cookie}; path=/")
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def do_HEAD(self) -> None:
        if not self.is_offline():
            self.answer("")

    def do_GET(self) -> None:
        words = urlsplit(self.path).path.strip("/").split("/")
        if words[:2] == ["fake", "offline"]:
            state["offline_until"] = time.monotonic() + float(words[2])
        self.answer(json.dumps(asked))

    def do_POST(self) -> None:
        fields = parse_qs(self.rfile.read(int(self.headers.get("Content-Length", 0))).decode(), keep_blank_values=True)
        form = {name: values[0] for name, values in fields.items()}
        if self.is_offline():
            return
        address = urlsplit(self.path)
        query = {name: values[0] for name, values in parse_qs(address.query).items()}
        what = query.get("link", "login")
        asked[what] = asked.get(what, 0) + 1
        if what == "login":
            if form.get("pass") != PASSWORD:
                return self.answer("<html><body>Login or Password invalid, please try again.</body></html>")
            state["session"] += 1
            state["pages"] = 0
            return self.answer("<html><body>Welcome</body></html>", cookie=f"session{state['session']}")
        if f"session{state['session']}" not in self.headers.get("Cookie", "") or state["pages"] >= EXPIRES_AFTER:
            return self.answer(NOT_LOGGED_IN)
        state["pages"] += 1
        self.answer(song_list(form) if what == "list" else song_text(int(query["id"])))


print(f"{len(SONGS)} invented songs at http://127.0.0.1:{options.port}", flush=True)
ThreadingHTTPServer(("127.0.0.1", options.port), Pages).serve_forever()
