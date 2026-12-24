#!/usr/bin/env python3
"""What a phone says of a TV that is long at something, or whose answer never comes, in a real browser.

    slow_check.py --language pl <address of a private songbook> <folder for the pictures>

The page's clock is shortened: 0.6 s stand for the 10 s after which it asks what the TV is at, 3.6 s for its longest wait of a
minute. So a TV that takes 13, 20 and 50 s takes 0.8, 1.2 and 3 s here.
"""
import sys
sys.dont_write_bytecode = True
from phone_check import Check, arguments
from sofa_check import Browser, browser
from stall_check import Stalls

import json
import os
import tempfile

TAKES = {"13 s": 0.8, "20 s": 1.2, "50 s": 3.0}
# Everything the page says in its messages and its lines for what went wrong
LISTEN = """window.SAID = []; for (const id of ['toastText', 'songError', 'whoError', 'makeError', 'roomError'])
    new MutationObserver(() => { if (el(id).textContent) SAID.push(el(id).textContent); }).observe(el(id), { childList:true, characterData:true, subtree:true });"""
IS_SAID = "SAID.includes(%s)"
LOADS = "isStarting && el('startNext').disabled && el('startNext').textContent === t('sofa.loading_now')"


class Slow(Stalls):
    def tell(self, path, *faults):
        self.line.asked, self.line.faults = [], {path: list(faults)}
        self.page.js("SAID.length = 0, hideToast()")

    def never(self, *keys):
        for key in keys:
            assert not self.page.js(f"SAID.some(text => text.includes(t('{key}')))"), (key, self.page.js("SAID"))
        assert not self.page.js("SAID.some(text => /sofa\\.|\\w_\\w/.test(text))"), self.page.js("SAID")

    def said(self, what, seconds=6):
        self.page.until(what, IS_SAID % what, seconds)

    def picture(self, name):
        self.page.picture(os.path.join(self.pictures, f"{name}-{self.lang}.png"))

    def empty(self):
        """Nothing runs and nothing waits."""
        self.line.faults = {}
        self.check.api("control", action="skip-song")
        for row in self.check.queue():
            self.check.api("control", action="remove-queue", songId=row["id"])
        self.page.js("closeSheets(), closeOpened()")
        self.page.until("nothing runs", "refreshControls().then(() => !isRunning() && !isWaiting() && !controls.queue.length && !isStarting)")

    def waiting(self, *songs):
        for song in songs:
            self.check.api("queue", action="add", client="somebodyelse", songId=song, singers=[{"name": self.name}], next=False)
        self.page.until("they wait", f"Promise.all([refresh(), refreshControls()]).then(() => controls.queue.length === {len(songs)})")

    def add(self):
        """Add and + without an answer: the queue tells whether it went in, and the song's name goes with the message."""
        page, line = self.page, self.line
        first, second = (json.dumps(song) for song in self.songs[:2])
        title = f"charts.get({first})[1]"
        add = f"openSong(charts.get({first})), pickSingers([{{ name:state.me }}]), el('singLater').click()"
        # At its own sheet, which is free again
        self.tell("/api/queue", "silent")
        page.js(add)
        assert page.js("el('singLater').disabled && el('singNext').disabled"), "one tap counts"
        page.until("why", "el('songError').textContent === t('sofa.add_unknown') && !el('singLater').disabled", 4)
        self.never("sofa.offline")
        self.picture("w1-add-without-an-answer")
        # The sheet is closed meanwhile, and another song's is open: that one is free, and nothing is written into it
        for then in ("closeSong()", f"openSong(charts.get({second})), pickSingers([{{ name:state.me }}])"):
            self.tell("/api/queue", "silent")
            page.js(f"closeSong(), {add}, {then}")
            assert "openSong" not in then or not page.js("el('singLater').disabled || el('whoAdd').disabled"), "the other song's Add"
            self.said(f"{title} + ': ' + t('sofa.add_unknown')")
            assert not page.js("el('songError').textContent") and line.count("/api/queue") == 1
        page.js("closeSheets()")
        # The +
        self.tell("/api/queue", "silent")
        page.js(f"state.soloDefaults = [{{ name:state.me }}], void quickAdd(charts.get({first}), document.querySelector('#songs .song .add'))")
        self.said(f"{title} + ': ' + t('sofa.add_unknown')")
        page.until("free", "!adding.size")
        # It went in, only the answer is lost; and slow answers: said as ever
        for fault in ("lost", 0.5):
            self.tell("/api/queue", fault)
            page.js(add)
            self.said(f"t('sofa.added', {title})")
            page.until("closed", "el('songSheet').hidden && !adding.size && !el('toastDo').hidden")
            self.never("sofa.add_unknown", "sofa.not_known", "sofa.offline")
            assert len(self.check.queue()) == 1
            self.empty()
        # A code nobody has words for
        page.js("singersRefused(20), singersRefused('mystery'), makeRefused('mystery')")
        assert page.js("[whoError, makeError].every(one => one.textContent === t('sofa.not_done')) && t('sofa.queue_20') === t('sofa.not_done')".replace("whoError", "el('whoError')", 1).replace("makeError", "el('makeError')", 1))
        page.js("whoError(''), makeRefused()")
        print(f"{self.lang}: Add without an answer", flush=True)

    def starts(self):
        """Start and Sing now while the TV loads for long: locked, "Loading…" beside the song it loads, and never a word of a TV
        that does not answer or of another phone."""
        page, line = self.page, self.line
        first, second = self.songs[:2]
        for how in ("sing-now", "play", "another one"):
            for what, seconds in TAKES.items():
                self.empty()
                self.waiting(first, second)
                if how == "play":
                    self.check.api("control", action="load-queue", songId=first)
                    page.until("it waits", "refreshControls().then(() => isWaiting() && controls.canPlay)")
                wanted = second if how == "another one" else first
                self.tell("/api/control", seconds)
                page.js(f"singNow({json.dumps(second)}), void 0" if how == "another one" else "startNext(), void 0")
                page.until("Loading", LOADS)
                page.js("el('startNext').click(), startNext(), void 0")
                assert page.js(f"songToCome().row[0] === {json.dumps(wanted)}"), "the song it loads"
                if seconds == 3.0:
                    # Long after ten seconds
                    page.until("asked what it is at", "new Promise(done => setTimeout(done, 1500, true))")
                    assert page.js(LOADS), "still"
                    self.picture(f"w2-loading-{how.replace(' ', '-')}")
                page.until(f"{how}, {what}: it runs", f"isRunning() && !isStarting && controls.onStage.songId === {json.dumps(wanted)}", 6)
                assert not page.js("SAID.length"), page.js("SAID")
                assert line.count("/api/control") == 1, "one tap"
        print(f"{self.lang}: a song that loads for long", flush=True)

    def ends(self):
        """How such a start ends: refused after long, started though the answer is lost, somebody else's song, or nobody knows."""
        page, line = self.page, self.line
        first, second = self.songs[:2]
        self.empty()
        self.waiting(first, second)
        self.tell("/api/control", 1.2)
        page.js("startNext(), void 0")
        self.check.api("control", action="remove-queue", songId=first)
        self.said("t('transport.gone')")
        page.until("free", "!isStarting")
        self.never("sofa.offline", "sofa.not_known")
        # The answer is lost: once the song runs there is nothing to say
        self.tell("/api/control", "lost")
        page.js("startNext(), void 0")
        page.until("it runs, and Start is free", "isRunning() && !isStarting", 3)
        assert not page.js("SAID.length"), page.js("SAID")
        # Somebody else's
        self.empty()
        self.waiting(first, second)
        self.tell("/api/control", "silent")
        page.js("startNext(), void 0")
        self.check.api("control", action="sing-now", songId=second)
        self.said("t('sofa.other_song')", 3)
        page.until("free", "!isStarting")
        self.never("sofa.offline", "sofa.not_known")
        # Never: after a minute it is not known, and Start is free
        self.empty()
        self.waiting(first)
        self.tell("/api/control", "silent")
        page.js("window.since = performance.now(), startNext(), void 0")
        self.said("t('sofa.not_known')")
        assert page.js("performance.now() - since") >= 3500, "not before a minute"
        page.until("free", "!isStarting && !el('startNext').disabled")
        self.never("sofa.offline")
        # What another start is refused with says nothing of another phone
        for lang, other in (("en", "phone"), ("pl", "telefon")):
            assert self.lang != lang or other not in page.js("t('sofa.loading') + t('sofa.other_song')"), "whose start it is"
        # The TV is gone: only now that is said
        line.asked, line.faults = [], {"/api/control": ["silent"], "/api/state": ["silent"] * 40}
        page.js("SAID.length = 0, startNext(), void 0")
        self.said("t('sofa.offline')", 12)
        page.until("free", "!isStarting")
        line.faults = {}
        page.until("the state again", "refresh()", 12)
        print(f"{self.lang}: how a long start ends", flush=True)

    def others(self):
        """Reading the folders again, a changed setting and a song being made that is stopped."""
        page, line = self.page, self.line
        self.empty()
        page.js("openTab('roomView')")
        page.until("the settings", "!roomBusy && roomSections.length > 0")
        rows = page.js("roomSections.flatMap(one => one.rows.map(row => ({ ...row, page:one.page })))")
        rescan = next(row for row in rows if row["id"].endswith("room_rescan"))
        switch = next(row for row in rows if row["kind"] == "switch" and not row["disabled"])
        press = f"openRoom({json.dumps(rescan['page'])}), roomRequest({{ action:'change', page:{json.dumps(rescan['page'])}, id:{json.dumps(rescan['id'])}, value:null }}), void 0"
        for what, seconds in TAKES.items():
            self.tell("/api/room", seconds)
            page.js(press)
            self.said("t('sofa.still_busy')", 3)
            assert page.js("roomBusy"), "locked"
            page.until(f"read again, {what}", "!roomBusy && !el('roomError').textContent", 5)
            self.never("sofa.offline", "sofa.not_known")
        self.tell("/api/room", "silent")
        page.js(press)
        page.until("nobody knows", "!roomBusy && el('roomError').textContent === t('sofa.not_known')", 6)
        self.never("sofa.offline")
        # A setting shows whether it changed
        self.tell("/api/room", "lost")
        page.js(f"roomRequest({{ action:'change', page:{json.dumps(switch['page'])}, id:{json.dumps(switch['id'])}, value:{json.dumps(not switch['value'])} }}), void 0")
        page.until("it changed", "!roomBusy", 6)
        assert page.js(f"roomSections.flatMap(one => one.rows).find(row => row.id === {json.dumps(switch['id'])}).value") != switch["value"]
        self.never("sofa.offline", "sofa.not_known")

        start = "make({ action:'start', client, source:'why waiting', words:null, singers:[{ name:state.me }] }, showJob), void 0"
        page.js("openTab('makeView')")
        for fault in (*TAKES.values(), "lost"):
            self.tell("/api/make")
            page.js(start)
            page.until("it is made", "jobId && !makingRequest")
            self.tell("/api/make", fault)
            page.js("stopMaking(), void 0")
            self.said("t('sofa.still_busy')", 3)
            assert page.js("makingRequest"), "locked"
            page.until("stopped", "!makingRequest && !jobId && !el('makeError').textContent", 6)
            self.never("sofa.offline", "sofa.not_known")
        page.js(start)
        page.until("it is made", "jobId && !makingRequest")
        self.tell("/api/make", "silent")
        page.js("stopMaking(), void 0")
        page.until("nobody knows", "!makingRequest && jobId && el('makeError').textContent === t('sofa.not_known')", 6)
        self.never("sofa.offline")
        page.js("stopMaking(), void 0")
        page.until("stopped", "!jobId && !makingRequest")
        print(f"{self.lang}: other things the TV is long at", flush=True)

    def long_enough(self):
        """The long messages stay about twice as long as the short ones."""
        stays = """(text => { const real = setTimeout; let last = 0;
            window.setTimeout = (act, ms) => { last = ms; return real(act, ms); };
            try { toast(text); } finally { window.setTimeout = real; }
            hideToast(); return last; })(%s)"""
        for text in ("t('sofa.not_known')", "'Waterloo: ' + t('sofa.add_unknown')"):
            assert 6500 <= self.page.js(stays % text) <= 12000, (text, self.page.js(stays % text))
        assert self.page.js(stays % "t('sofa.too_late')") == 3500, "a short one"
        print(f"{self.lang}: how long a message stays", flush=True)

    def run(self):
        self.join()
        self.page.go(self.base + "/")
        self.page.until("the songs, in the language", f"document.documentElement.lang === '{self.lang}' && state?.me && library !== null && !!controls")
        self.name = self.page.js("state.me")
        self.page.js(f"void (changeMs = 600, slowMs = 3600); {LISTEN}")
        self.songs = [row[0] for row in self.check.songs()[0]]
        self.long_enough()
        self.add()
        self.starts()
        self.ends()
        self.others()
        assert not self.page.js("window.ERRORS.length"), self.page.js("ERRORS")


def main():
    args = arguments(pictures=True)
    program = browser()
    if not program:
        print("no headless browser here: set SOFA_BROWSER", file=sys.stderr)
        return 2
    os.makedirs(args.pictures, exist_ok=True)
    lang = args.language or "en"
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        page = Browser(program, profile)
        try:
            page.open_page()
            page.send("Emulation.setDeviceMetricsOverride", {"width": 360, "height": 640, "deviceScaleFactor": 2, "mobile": True})
            page.send("Page.addScriptToEvaluateOnNewDocument", {"source": "window.ERRORS = []; for (const type of ['error', 'unhandledrejection'])"
                      " addEventListener(type, event => ERRORS.push(String(event.reason || event.message)));"})
            Slow(page, Check(args), lang, args.pictures).run()
        except Exception:
            page.picture(os.path.join(args.pictures, f"failed-slow-{lang}.png"))
            print("said:", page.js("window.SAID"), "errors:", page.js("window.ERRORS"), file=sys.stderr)
            raise
        finally:
            page.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
