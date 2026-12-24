#!/usr/bin/env python3
"""The page over a connection that goes silent, in a real browser, in both languages.

    stall_check.py <address of a private songbook> <folder for the pictures>

A proxy here loses what it is told to: a connection is accepted, the question read, and no answer ever comes (as when a
computer answers from another of its addresses, or a phone slept), or it is closed without an answer, or in the middle of
one. The songs must be there within 4 s of opening the page, the page must say that it tries again, and what changes
something must be sent once only.
"""
import sys
sys.dont_write_bytecode = True
from phone_check import Check, arguments, wait_for
from parts_check import press, tab
from sofa_check import Browser, browser, fits, shown

import json
import os
import socket
import tempfile
import threading
import time
from urllib.parse import urlsplit

SONGS = "typeof library !== 'undefined' && library !== null && document.querySelectorAll('#songs .song').length > 0"
WITHIN_MS = 4000

# The page gives the list up, but the browser ends that request only half a second later: on a busy phone the next question
# can be there before the end of the one given up. Until then the browser's cache still writes the first answer down.
ENDS_LATE = """(() => { const real = window.fetch; window.fetch = (path, how) => {
    if (!how?.signal || !String(path).startsWith('/api/library')) return real(path, how);
    const late = new AbortController();
    const givenUp = new Promise((_, no) => how.signal.addEventListener('abort', () => { no(how.signal.reason); setTimeout(() => late.abort(), 500); }));
    givenUp.catch(() => {});
    return Promise.race([real(path, { ...how, signal:late.signal }), givenUp]).then(answer => {
        const reader = answer.body.getReader();
        return { status:answer.status, headers:answer.headers, body:{ getReader:() => ({ read:() => Promise.race([reader.read(), givenUp]) }) } };
    }); }; })()"""


class Line:
    """A TCP proxy. `faults`: path -> list of faults, one for each question to that path: 'silent', 'closed', 'half', 'lost' (the
    TV does it, its answer never comes) or a number: for so many seconds the TV is busy with it."""

    def __init__(self, port):
        self.target, self.faults, self.asked, self.dead = port, {}, [], set()
        self.open = set()
        self.server = socket.create_server(("127.0.0.1", 0))
        self.port = self.server.getsockname()[1]
        threading.Thread(target=self.accept, daemon=True).start()

    def accept(self):
        while True:
            phone, _ = self.server.accept()
            self.open.add(phone)
            threading.Thread(target=self.serve, args=(phone,), daemon=True).start()

    def lose_all(self):
        """Every connection open now is lost, and neither side hears of it."""
        self.dead |= self.open

    def serve(self, phone):
        tv, half = socket.create_connection(("127.0.0.1", self.target)), threading.Event()
        threading.Thread(target=self.answers, args=(tv, phone, half), daemon=True).start()
        try:
            while data := phone.recv(1 << 16):
                fault = None
                if data.split(b" ", 1)[0] in (b"GET", b"POST", b"HEAD"):
                    data = self.whole(phone, data)
                    method, address = data.split(b" ", 2)[:2]
                    path = urlsplit(address.decode()).path
                    body = data.split(b"\r\n\r\n", 1)[1].decode(errors="replace") if b"\r\n\r\n" in data else ""
                    self.asked.append((method.decode(), path, body, id(phone)))
                    fault = self.faults[path].pop(0) if self.faults.get(path) else None
                if fault == "silent":
                    self.dead.add(phone)
                if phone in self.dead:
                    continue
                if fault == "closed":
                    break
                if fault == "half":
                    half.set()
                if fault == "lost":
                    self.dead.add(phone)
                if isinstance(fault, float):
                    time.sleep(fault)
                tv.sendall(data)
        except OSError:
            pass
        self.open.discard(phone)
        for end in (phone, tv):
            try:
                end.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass

    @staticmethod
    def whole(phone, data):
        """The question with all of its body, which may come in a packet of its own."""
        while b"\r\n\r\n" not in data and (more := phone.recv(1 << 16)):
            data += more
        head, _, body = data.partition(b"\r\n\r\n")
        size = next((int(line.split(b":")[1]) for line in head.split(b"\r\n") if line.lower().startswith(b"content-length:")), 0)
        while len(body) < size and (more := phone.recv(1 << 16)):
            data, body = data + more, body + more
        return data

    def answers(self, tv, phone, half):
        try:
            while data := tv.recv(1 << 16):
                if phone in self.dead:
                    continue
                if half.is_set():
                    # The head and a little of the list, then silence
                    phone.sendall(data[:data.index(b"\r\n\r\n") + 40])
                    self.dead.add(phone)
                    continue
                phone.sendall(data)
        except OSError:
            pass
        # Also when the server has reset it: a phone hears of that
        if phone not in self.dead:
            try:
                phone.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass

    def count(self, path):
        return sum(asked[1] == path for asked in self.asked)

    def told(self):
        return [json.loads(body) for _, path, body, _ in self.asked if path == "/api/opened"]


class Stalls:
    def __init__(self, page, check, lang, pictures):
        self.page, self.check, self.lang, self.pictures = page, check, lang, pictures
        self.line = Line(urlsplit(check.base).port)
        self.base = f"http://127.0.0.1:{self.line.port}"

    def join(self):
        page = self.page
        page.send("Page.addScriptToEvaluateOnNewDocument", {"source": f"""
            (() => {{ const seen = () => {{ if ({SONGS}) window.songsAt = performance.now(); else requestAnimationFrame(seen); }};
              requestAnimationFrame(seen); }})()"""})
        page.go(self.base + "/")
        page.js(f"localStorage.setItem('sofa_lang', '{self.lang}')")
        page.until("the page", "typeof state !== 'undefined' && !!state")
        page.js(f"call('/api/singers', {{ action:'join', client, name:'Ania {self.lang}' }}).then(refresh)")
        page.until("the songs", SONGS)
        self.told()

    def told(self):
        """What the page told the app of its opening: one thing, once."""
        end = time.monotonic() + 5
        while not self.line.told() and time.monotonic() < end:
            time.sleep(0.05)
        [told] = self.line.told()
        return told

    def left(self):
        """Closed while the list is still on its way."""
        page, line = self.page, self.line
        page.send("Network.clearBrowserCache")
        line.asked, line.faults = [], {"/api/library": ["silent"]}
        page.send("Page.navigate", {"url": self.base + "/"})
        page.until("the page", "typeof state !== 'undefined' && !!state")
        page.send("Page.navigate", {"url": "about:blank"})
        told = self.told()
        assert told["from"] == "left", told
        print(f"{self.lang}: closed too early: told {told}", flush=True)

    def load(self, what, faults, tries, came="sent", keeps=False, picture=None, limit=WITHIN_MS):
        """Opens the page as a phone that was here before but has no list."""
        page, line = self.page, self.line
        page.send("Page.navigate", {"url": "about:blank"})
        if not keeps:
            page.send("Network.clearBrowserCache")
        line.asked, line.faults = [], {path: list(kinds) for path, kinds in faults.items()}
        page.send("Page.navigate", {"url": self.base + "/"})
        if picture:
            page.until("it says that it tries again", shown("#trying"), 4)
            fits(page, picture)
            page.picture(os.path.join(self.pictures, f"{picture}-{self.lang}.png"))
        page.until(what, "window.songsAt > 0", 8)
        took = page.js("songsAt")
        if took > limit:
            print(what, line.asked, page.js("""performance.getEntriesByType('resource').map(e =>
                [e.name, e.startTime, e.requestStart, e.responseStart, e.responseEnd].join(' '))"""), sep="\n", file=sys.stderr)
        assert took <= limit, f"{what}: the songs after {took:.0f} ms"
        page.until("the notice goes", "!" + shown("#trying"))
        told = self.told()
        # A broken connection that was used before is replaced by the browser itself, without a word to the page
        closed = any("closed" in kinds for kinds in faults.values())
        assert told["from"] == came and (told["tries"] == tries or closed and told["tries"] == 1), (what, told)
        assert not any(line.faults.values()), (what, "a fault was not met", line.faults)
        print(f"{self.lang}: {what}: the songs after {took:.0f} ms, told {told}", flush=True)

    def pocket(self):
        """All the phone's connections are lost while it sleeps; the next look at the queue comes on a new one."""
        page, line = self.page, self.line
        line.lose_all()
        since = time.monotonic()
        tab(page, "queueView")
        page.js("window.wokeAt = performance.now(); controls = null; refreshControls().then(() => window.queueAt = performance.now())")
        page.until("the queue after a pocket", "window.queueAt > 0 && controls !== null", 8)
        took = page.js("queueAt - wokeAt")
        assert took <= WITHIN_MS, f"after a pocket {took:.0f} ms"
        print(f"{self.lang}: after a pocket: the queue in {took:.0f} ms ({time.monotonic() - since:.1f} s in all)", flush=True)

    def once(self):
        """What changes something is never repeated by the page, also when no answer comes."""
        page, line = self.page, self.line
        line.asked, line.faults = [], {"/api/singers": ["silent"]}
        page.js("void call('/api/singers', { action:'add', name:'Nobody' }).catch(() => {})")
        time.sleep(4.5)
        assert line.count("/api/singers") == 1, line.asked
        print(f"{self.lang}: a change is sent once", flush=True)

    def given_up(self):
        """A change without an answer: its buttons are free after its time, the state is asked for and says what is known."""
        page, line = self.page, self.line
        assert page.js("changeMs") <= 10000
        page.js("void (changeMs = 600)")
        for path, act, free in (("/api/control", "control({ action:'keep', value:1 })", "true"),
                                ("/api/background", "changeMusic('skip')", "!changingMusic"),
                                ("/api/rate", "(given.liked = 2, givenFor = 'r', state.rating = { round:'r' }, rate('liked', 5))", "given.liked === 2")):
            line.asked, line.faults = [], {path: ["silent"]}
            page.js(f"hideToast(), void {act}")
            assert free == "true" or not page.js(free), path
            page.until(f"{path}: free, and it is said", f"{free} && el('toast').classList.contains('show') && el('toastText').textContent === t('sofa.not_known')", 3)
            changed = next(i for i, asked in enumerate(line.asked) if asked[1] == path)
            wait_for("a new look at the state", lambda: any(asked[1] == "/api/state" for asked in line.asked[changed + 1:]))
            assert line.count(path) == 1, line.asked
        print(f"{self.lang}: a change without an answer is given up", flush=True)

    def run(self):
        self.join()
        self.load("a good connection", {}, 1)
        self.load("a list kept from before", {}, 1, "kept", keeps=True)
        self.load("the list's first connection silent", {"/api/library": ["silent"]}, 2)
        self.load("the first connection of list and state silent", {"/api/library": ["silent"], "/api/state": ["silent"]}, 2)
        self.load("two silent connections each", {"/api/library": ["silent"] * 2, "/api/state": ["silent"] * 2}, 3,
                  picture="t1-trying", limit=6000)
        self.load("the first connection closed", {"/api/library": ["closed"], "/api/state": ["closed"]}, 2)
        self.load("silent in the middle of the list", {"/api/library": ["half"]}, 2)
        late = self.page.send("Page.addScriptToEvaluateOnNewDocument", {"source": ENDS_LATE})["identifier"]
        self.load("silent in the middle, and the browser ends it late", {"/api/library": ["half"]}, 2)
        self.page.send("Page.removeScriptToEvaluateOnNewDocument", {"identifier": late})
        self.pocket()
        self.once()
        self.given_up()
        self.left()


def main():
    args = arguments(pictures=True)
    check = Check(args)
    program = browser()
    if not program:
        print("no headless browser here: set SOFA_BROWSER", file=sys.stderr)
        return 2
    os.makedirs(args.pictures, exist_ok=True)
    for lang in [args.language] if args.language else ("en", "pl"):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
            page = Browser(program, profile)
            try:
                page.open_page()
                Stalls(page, check, lang, args.pictures).run()
            except Exception:
                page.picture(os.path.join(args.pictures, f"failed-{lang}.png"))
                raise
            finally:
                page.close()
    check.report()
    return 0


if __name__ == "__main__":
    sys.exit(main())
