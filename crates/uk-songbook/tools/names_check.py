#!/usr/bin/env python3
"""Names belong to one evening (docs/ui, rule 20): two phones in real browsers, once in English, once in Polish.

    names_check.py <address of a private songbook without names, a queue or an open evening> <folder for the pictures>
    names_check.py --empty | --kept <address> <any folder>     after a restart: is everything gone, or still there?

A name that has a phone asks before it moves, and its songs and microphone stay with it; the phone that had it is asked who it
is. Somebody removed leaves the queue. The evening ends before a song, without a summary, and after one, with it; each
time nothing is left. Every tap is a real one at the button's place.
"""

import sys
sys.dont_write_bytecode = True
from phone_check import Check, arguments
from parts_check import Parts, press, tab
from sofa_check import Browser, browser, fits, shown, type_into

import json
import os
import tempfile

RUNS = {"en": ("Ania", "Tomek"), "pl": ("Ola", "Kuba")}


class Names:
    def __init__(self, phones, check, lang, pictures):
        self.first, self.second = phones
        self.check, self.lang, self.pictures = check, lang, pictures
        self.one, self.two = RUNS[lang]
        self.singles, self.duets = check.songs()

    def picture(self, page, name):
        fits(page, name)
        page.picture(os.path.join(self.pictures, f"{name}-{self.lang}.png"))

    def open(self, page):
        page.go(self.check.base + "/")
        page.js(f"localStorage.clear(); sessionStorage.clear(); localStorage.setItem('sofa_lang', '{self.lang}')")
        page.go(self.check.base + "/")
        page.until("the join view", shown("#joinView") + f" && document.documentElement.lang === '{self.lang}'")

    def join(self, page, name):
        type_into(page, "#joinName", name)
        press(page, "#joinSend")
        page.until(name + " joined", f"state.me === {json.dumps(name)} && " + shown("#songsView"))

    def add(self, song, *singers):
        before = self.check.queue()
        self.check.api("queue", action="add", songId=song[0], singers=list(singers), client="0123456789abcdef")
        return self.check.added(before, song)["id"]

    def assert_empty(self):
        state, controls = self.check.api("state"), self.check.api("controls")
        assert not state["singers"] and not state["canEnd"] and not controls["queue"], (state, controls["queue"])
        assert not any(mic["holder"] or mic["unnamedVoice"] for mic in state["mics"]), state["mics"]
        assert not state["soloDefaults"] and not state["duetDefaults"] and not controls["title"], controls["title"]
        assert not self.check.api("tonight")["session"]

    def assert_over(self):
        self.assert_empty()
        assert not self.check.api("state")["rating"], "no phone is asked about the last evening's song"
        for page in (self.first, self.second):
            page.until("the stars are gone", "refresh().then(() => !" + shown("#rateCard") + ")")

    def prepare(self):
        self.assert_empty()
        self.open(self.first)
        assert not self.first.js(shown("#joinTonight")), "nobody is there yet"
        self.join(self.first, self.one)
        self.check.api("singers", action="add", name=self.two)
        self.own = self.add(self.singles[0], {"name": self.one})
        self.both = self.add(self.duets[0], {"name": self.one, "voice": 0}, {"name": self.two, "voice": 1})
        self.mic = next(mic["mic"] for mic in self.check.api("state")["mics"] if mic["usable"])
        self.check.api("mics", action="take", mic=self.mic, name=self.one)

    def claim(self):
        first, second, check = self.first, self.second, self.check
        self.open(second)
        second.until("tonight's names", "document.querySelectorAll('#joinNames button').length === 2")
        self.picture(second, "n1-join")
        # Typing it leads to the same question
        type_into(second, "#joinName", self.one.lower())
        press(second, "#joinSend")
        second.until("the question", shown("#claimSheet"))
        assert second.js("el('joinError').textContent")
        press(second, "#claimSheet .btn.g")
        press(second, f"#joinNames [data-claim='{self.one}']")
        second.until("the question", shown("#claimSheet"))
        self.picture(second, "n2-claim")
        assert check.api("state")["singers"][0]["hasPhone"] and first.js("state.me") == self.one, "asked first"
        queue = check.api("controls")["singers"]
        press(second, "#claimYes")
        second.until("the name moved", f"state.me === {json.dumps(self.one)} && " + shown("#songsView"))
        first.until("the old phone is asked", shown("#joinView"))
        assert self.one in first.js("el('joinError').textContent")
        assert first.js("el('joinName').value") == self.one, "its own last name is offered"
        self.picture(first, "n3-moved")
        after = check.api("state")
        assert check.api("controls")["singers"] == queue and [s["name"] for s in after["singers"]] == [self.one, self.two]
        assert next(mic["holder"] for mic in after["mics"] if mic["mic"] == self.mic) == self.one
        # Nobody's phone has this one: no question
        press(first, f"#joinNames [data-claim='{self.two}']")
        first.until("the other name", f"state.me === {json.dumps(self.two)} && " + shown("#songsView"))

    def remove(self):
        first, second, check = self.first, self.second, self.check
        tab(first, "homeView")
        first.until("the names", shown("#singersHint"))
        first.js("el('singersHint').scrollIntoView({ block:'center', behavior:'instant' })")
        self.picture(first, "n4-names")
        press(first, f"#singers [data-singer='{self.one}']")
        first.until("what happens", shown("#sheetNote"))
        self.picture(first, "n5-remove")
        press(first, "#sheetRemove")
        first.until("removed", "state.singers.length === 1")
        second.until("the removed phone is asked", shown("#joinView"))
        ids = [row["id"] for row in check.queue()]
        assert self.own not in ids and self.both in ids, ids
        assert check.api("controls")["singers"][self.both] == [{"name": self.two, "voice": 1}]
        assert not any(mic["holder"] for mic in check.api("state")["mics"])

    def ask_the_end(self, picture):
        page = self.first
        tab(page, "homeView")
        press(page, "#endEvening")
        self.picture(page, picture)
        press(page, "#eveningEnd")

    def end_unsung(self):
        page = self.first
        self.ask_the_end("n6-end-question")
        page.until("the end", shown("#joinView"))
        assert not page.js(shown("#eveningSheet")), "nothing was sung: no summary"
        assert page.js("el('joinName').value") == self.two
        self.picture(page, "n7-new-evening")
        self.assert_over()

    def end_sung(self):
        page = self.first
        self.join(page, self.one)
        assert not page.js(shown("#rateCard")), "the last evening's song"
        parts = Parts(page, self.check, self.lang, self.pictures)
        song = next(row for row in self.singles if row[1] == "Waterloo")
        entry = self.add(song, {"name": self.one})
        entry = next(row for row in self.check.queue() if row["id"] == entry)
        self.add(next(row for row in self.singles if row != song), {"name": self.one})
        tab(page, "queueView")
        press(page, "#startNext")
        parts.sing(entry)
        self.ask_the_end("n8-end-question-sung")
        page.until("the summary", shown("#eveningSummary") + " && document.querySelectorAll('#eveningSongs .it').length === 1")
        page.until("a new evening", shown("#joinView"))
        self.picture(page, "n9-summary")
        press(page, "#eveningClose")
        self.assert_over()

    def run(self):
        for part in (self.prepare, self.claim, self.remove, self.end_unsung, self.end_sung):
            part()
            print(f"{self.lang}: {part.__name__} works", flush=True)


def main():
    restarted = next((way for way in ("--empty", "--kept") if way in sys.argv), None)
    if restarted:
        sys.argv.remove(restarted)
    args = arguments(pictures=True)
    check = Check(args)
    if restarted:
        state = check.api("state")
        left = bool(state["singers"]), bool(check.queue()), state["canEnd"]
        assert left == (restarted == "--kept",) * 3, left
        print("after the restart:", restarted[2:], flush=True)
        return 0
    program = browser()
    if not program:
        print("no headless browser here: set SOFA_BROWSER", file=sys.stderr)
        return 2
    os.makedirs(args.pictures, exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as one, \
            tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as two:
        phones = [Browser(program, one), Browser(program, two)]
        lang = None
        try:
            for page in phones:
                page.open_page()
            for lang in [args.language] if args.language else RUNS:
                Names(phones, check, lang, args.pictures).run()
        except Exception:
            for number, page in enumerate(phones):
                page.picture(os.path.join(args.pictures, f"failed-{lang}-{number + 1}.png"))
            raise
        finally:
            for page in phones:
                page.close()
            check.report()
    return 0


if __name__ == "__main__":
    sys.exit(main())
