#!/usr/bin/env python3
"""Names belong to one evening (docs/ui, rule 20): two phones in real browsers, once in English, once in Polish.

    names_check.py <address of a private songbook without names, a queue or an open evening> <folder for the pictures>
    names_check.py --empty | --kept <address> <any folder>     after a restart: is everything gone, or still there?

A name that has a phone asks before it moves, and its songs and microphone stay with it; the phone that had it is asked who it
is. Somebody removed leaves the queue. The evening ends before a song, without a summary, and after one, with it; each
time nothing is left. A free microphone goes from one phone to somebody without a phone and to somebody with one, who moves
when they had another (rule 21). Every tap is a real one at the button's place.
"""

import sys
sys.dont_write_bytecode = True
from phone_check import Check, arguments, wait_for
from parts_check import Parts, press, tab
from sofa_check import Browser, browser, fits, shown, stage, type_into

import json
import os
import tempfile
import time

RUNS = {"en": ("Ania", "Tomek"), "pl": ("Ola", "Kuba")}
WITHOUT_PHONE = {"en": "Kasia", "pl": "Zosia"}


def people(page):
    """People and microphones, by its row in Tonight."""
    tab(page, "homeView")
    # The scores come after the page and push the rows down
    page.until("the scores", "tonight !== null")
    press(page, "#peopleOpen")
    page.until("people and microphones", shown("#peopleView"))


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
        assert not any("name" in one for one in state["soloDefaults"] + state["duetDefaults"]), state["soloDefaults"]
        assert not controls["title"], controls["title"]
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
        # After a song the app closes the singers' microphones and opens all of them again: a moment without any
        begun = time.monotonic()
        self.mic = wait_for("a microphone", lambda: next(
            (mic["mic"] for mic in self.check.api("state")["mics"] if mic["usable"]), None), 5)
        print(f"{self.lang}: a microphone after {time.monotonic() - begun:.2f} s", flush=True)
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
        press(second, "#claimNo")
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
        people(first)
        first.until("the names", shown("#singers"))
        first.js("el('singers').scrollIntoView({ block:'center', behavior:'instant' })")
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

    def give(self):
        first, second, check = self.first, self.second, self.check
        guest = WITHOUT_PHONE[self.lang]
        self.join(first, self.one)
        self.join(second, self.two)
        one, two = [mic["mic"] for mic in check.api("state")["mics"] if mic["usable"]][:2]
        holder = lambda slot: next(mic["holder"] for mic in check.api("state")["mics"] if mic["mic"] == slot)
        row = lambda slot: f"document.querySelector('#mics [data-slot=\"{slot}\"]')"
        for page in (first, second):
            people(page)
        first.until("both choices", shown(f"#mics [data-mic='{one}']") + " && " + shown(f"#mics [data-give='{one}']"))
        first.js("el('mics').scrollIntoView({ block:'center', behavior:'instant' })")
        self.picture(first, "g1-free")
        # Somebody without a phone: a new name
        press(first, f"#mics [data-give='{one}']")
        first.until("the sheet", shown("#micSheet"))
        assert not first.js(shown("#micName")) and not first.js(shown("#micPeople [data-moves=true]")), "names first"
        self.picture(first, "g2-give")
        press(first, "#micOther")
        first.until("a new name", shown("#micName"))
        press(first, "#micSave")
        first.until("an empty name is refused", "el('micError').textContent === t('sofa.refused_empty')")
        type_into(first, "#micName", guest)
        first.js("refresh()")
        assert first.js("el('micName').value") == guest, "the page's own look at the state keeps what is typed"
        self.picture(first, "g3-new-name")
        press(first, "#micSave")
        first.until("given", f"{row(one)}.dataset.holder === {json.dumps(guest)} && !" + shown("#micSheet"))
        assert {"name": guest, "hasPhone": False} in check.api("state")["singers"]
        # Somebody with a phone, who sees it there
        press(first, f"#mics [data-give='{two}']")
        press(first, f"#micPeople [data-singer='{self.two}']")
        second.until("the other phone has it", f"{row(two)}.dataset.holder === {json.dumps(self.two)}")
        # They already hold one: they move, the old one is free
        check.api("singers", action="remove", name=guest)
        first.until("free again", shown(f"#mics [data-give='{one}']"))
        press(first, f"#mics [data-give='{one}']")
        first.until("what happens", shown(f"#micPeople [data-singer='{self.two}'][data-moves=true]"))
        self.picture(first, "g4-moves")
        press(first, f"#micPeople [data-singer='{self.two}']")
        second.until("moved", f"{row(one)}.dataset.holder === {json.dumps(self.two)} && !{row(two)}.dataset.holder")
        assert (holder(one), holder(two)) == (self.two, None)
        second.js("el('mics').scrollIntoView({ block:'center', behavior:'instant' })")
        self.picture(second, "g5-moved")
        tab(first, "homeView")
        press(first, "#endEvening")
        press(first, "#eveningEnd")
        for page in (first, second):
            page.until("the end", shown("#joinView"))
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
        stage(page, "next")
        press(page, "#startNext")
        parts.sing(entry)
        assert self.check.api("tonight")["session"], "the song does not count: the voice was not heard in it"
        # The page's own look at the state may be answered before the end of the evening is: the summary is there all the same
        page.js("(() => { const real = window.fetch; window.fetch = async (url, how) => { const answer = await real(url, how);"
                " if (String(url).includes('/api/evening')) { window.fetch = real; await refresh();"
                " window.stateFirst = !el('joinView').hidden; } return answer; }; })()")
        self.ask_the_end("n8-end-question-sung")
        page.until("the summary", shown("#overView") + " && document.querySelectorAll('#overSongs .song').length === 1")
        assert page.js("window.stateFirst"), "the state came first"
        assert page.js("!state.me && el('tabs').hidden && el('stage').hidden"), "a name is asked for once the summary is closed"
        self.picture(page, "n9-summary")
        press(page, "#eveningClose")
        page.until("a new evening", shown("#joinView"))
        self.assert_over()

    def run(self):
        for part in (self.prepare, self.claim, self.remove, self.end_unsung, self.give, self.end_sung):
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
