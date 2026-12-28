#!/usr/bin/env python3
"""The PIN, a name, and People and microphones, on two phones in real browsers, in both languages.

    people_check.py <address of a private songbook without names> <folder for the pictures>

What `names_check.py` does not do: the PIN page, every refusal, a connection that is lost, blocked storage, and each state of a
microphone. `tests/songbook/people_browser_tests.rs` does what no phone can do. Every page is measured and pictured at 360 x 640
and 412 x 915.
"""

import sys
sys.dont_write_bytecode = True
from phone_check import arguments, Check, wait_for
from parts_check import press, tab
from sofa_check import Browser, browser, shown, type_into

import json
import os
import tempfile

SIZES = [(360, 640), (412, 915)]
NAMES = {"en": ("Ania", "Tomek", "Kasia"), "pl": ("Ola", "Kuba", "Zosia")}
LONG = "Konstantynopolitanczykow"  # as long as a name can be
WAIT = "document.fonts.ready.then(() => new Promise(done => setTimeout(() => done(true), 300)))"


def quoted(text):
    return json.dumps(text)


class People:
    def __init__(self, phones, check, lang, pictures):
        self.first, self.second = phones
        self.check, self.lang, self.pictures = check, lang, pictures
        self.one, self.two, self.guest = NAMES[lang]

    # ── Help
    def look(self, page, name):
        """Nothing is wider than the screen, nothing to tap is smaller than 44 px, and pictures of it."""
        for width, height in SIZES:
            page.send("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 2, "mobile": True})
            page.js(WAIT)
            wide = page.js("Math.max(document.documentElement.scrollWidth, document.body.scrollWidth)")
            assert wide <= width, f"{name}: {wide} px wide on a {width} px screen"
            small = page.js("""[...document.querySelectorAll('main button, main input, .sheet button, .sheet input')]
                .filter(one => one.checkVisibility() && (one.getBoundingClientRect().height < 43.5 || one.getBoundingClientRect().width < 43.5))
                .map(one => one.id || one.textContent)""")
            assert not small, f"{name}: too small for a finger: {small}"
            out = page.js("""[...document.querySelectorAll('.sheet:not([hidden]) button, #mics button, #singers button, .join button')]
                .filter(one => one.checkVisibility() && (one.getBoundingClientRect().left < 0 || one.getBoundingClientRect().right > innerWidth
                  || one.scrollWidth > one.clientWidth + 1)).map(one => one.id || one.textContent)""")
            assert not out, f"{name}: cut off at {width} px: {out}"
            page.picture(os.path.join(self.pictures, f"{name}-{self.lang}-{width}.png"))

    def text(self, page, selector, key, *values):
        wanted = f"t({', '.join(quoted(one) for one in (key, *values))})"
        page.until(f"{selector}: {key}", f"document.querySelector({quoted(selector)}).textContent === {wanted}")
        assert page.js(wanted) != key, f"{key} has no text"

    def does(self, what):
        """What no phone can do: the test's Rust side does it when it finds a file of this name, and takes the file away."""
        asked = os.path.join(self.pictures, "do " + what)
        open(asked, "w").close()
        wait_for(what, lambda: not os.path.exists(asked))

    def offline(self, page, press_it, selector):
        """The Wi-Fi is gone for one command: said at the field, nothing sent twice, and it works again after it."""
        page.js("window.realFetch = window.fetch; window.asked = 0; window.fetch = (url, how) => how?.method === 'POST'"
                # The page's own line for the app's log (how the opening went) is no change, and comes when the songs do
                " && !String(url).includes('/api/opened') ? (window.asked++, Promise.reject(new TypeError('gone'))) : window.realFetch(url, how)")
        press_it()
        self.text(page, selector, "sofa.not_known")
        assert page.js("window.asked") == 1, "a change is sent once"
        page.js("window.fetch = window.realFetch")

    def silent(self, page, press_it, locked, selector, is_done=False):
        """The TV gets one command (`is_done`: and does it), but its answer never comes. The buttons wait, then it is said at the
        field, the state is asked for at once, and nothing is sent twice. The page's wait is shortened."""
        page.js("""changeMs = 600; window.realFetch = window.fetch; window.asked = 0; window.gaveUp = window.stateAt = null;
            window.fetch = (url, how) => {
              if (gaveUp && !stateAt && String(url).includes('/api/state')) stateAt = performance.now();
              if (how?.method !== 'POST' || String(url).includes('/api/opened')) return realFetch(url, how);
              asked++;
              if (%s) realFetch(url, { ...how, signal:undefined });
              return new Promise((_, no) => how.signal?.addEventListener('abort', () => { gaveUp = performance.now(); no(new DOMException('silent', 'AbortError')); }));
            }""" % json.dumps(is_done))
        press_it()
        assert page.js(f"asked === 1 && ({locked})"), "locked while it waits"
        press_it()
        page.until("the state is asked for again", "gaveUp && stateAt")
        assert page.js("stateAt - gaveUp") < 500, "at once"
        self.text(page, selector, "sofa.not_known")
        page.until("free again", f"!({locked})")
        assert page.js("asked") == 1, "a change is sent once"
        page.js("window.fetch = realFetch; changeMs = 10000")

    def open(self, page, lang=None):
        page.go(self.check.base + "/")
        page.js(f"localStorage.clear(); sessionStorage.clear(); {'localStorage.setItem(`sofa_lang`, `' + lang + '`)' if lang else ''}")
        page.go(self.check.base + "/")

    def people(self, page):
        tab(page, "homeView")
        # The scores come after the page and push the rows down
        page.until("the scores", "tonight !== null")
        press(page, "#peopleOpen")
        page.until("people and microphones", shown("#peopleView"))
        assert page.js("!el('tabs').hidden && !el('stage').hidden && document.querySelector('.tabs .on').dataset.tab === 'homeView'")

    def mic(self, slot):
        return next(mic for mic in self.check.api("state")["mics"] if mic["mic"] == slot)

    def row(self, slot):
        return f"#mics [data-slot='{slot}']"

    def about(self, page, slot, key, *values):
        page.js("refresh()")
        self.text(page, self.row(slot) + " small", key, *values)

    # ── Parts
    def pin(self):
        page = self.first
        self.does("pin")
        page.send("Network.clearBrowserCache")
        self.open(page)
        page.until("the PIN page", shown("#pinView"))
        assert page.js("el('tabs').hidden && el('stage').hidden"), "no tabs, no stage before joining"
        assert not page.js("el('pinError').textContent"), "nobody has typed one yet"
        # The language is chosen here already, and stays
        for code in ("pl" if self.lang == "en" else "en", self.lang):
            page.js(f"el('langPick').value = '{code}'; el('langPick').dispatchEvent(new Event('change'))")
            page.until("the language " + code, f"document.documentElement.lang === '{code}' && el('pinSend').textContent === t('sofa.pin_open')")
        self.look(page, "pp01-pin")
        over = page.js("document.documentElement.scrollHeight - innerHeight")
        assert over <= 0, f"the PIN page is {over} px taller than the screen"
        type_into(page, "#pinInput", "99")
        # A tap too many is no second wrong one
        assert page.js("""(() => { const real = window.fetch; let asked = 0; window.fetch = (...all) => { asked += String(all[0]).includes('verify-pin'); return real(...all); };
            el('pinSend').click(); el('pinSend').click(); window.fetch = real; return asked; })()""") == 1
        self.text(page, "#pinError", "sofa.pin_wrong")
        self.look(page, "pp02-pin-wrong")
        # The Wi-Fi is gone: it asks four times, then says so, and the button works again
        page.js("window.realFetch = window.fetch; window.fetch = () => Promise.reject(new TypeError('gone'));"
                " sendPin().then(() => window.fetch = window.realFetch)")
        self.text(page, "#pinError", "sofa.offline")
        page.until("it is over", "window.fetch === window.realFetch && !el('pinSend').disabled")
        type_into(page, "#pinInput", "1234")
        page.js("el('pinInput').focus()")
        page.send("Input.dispatchKeyEvent", {"type": "keyDown", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "text": "\r"})
        page.until("the join page", shown("#joinView"))
        assert page.js("document.documentElement.lang") == self.lang and page.js("inTab.get('sofa_pin')") == "1234"
        assert page.js("songsAhead.then(answer => answer.ok)"), "the songs are asked for while the name is typed"
        self.does("no pin")

    def pin_wait(self):
        """Five wrong ones: it counts down, and nothing can be sent meanwhile. A changed PIN takes a phone out of a sheet."""
        page = self.first
        press(page, "#singers .me")
        page.until("a sheet is open", shown("#sheet"))
        self.does("pin")
        page.js("refresh()")
        page.until("the PIN is asked for", shown("#pinView"))
        assert page.js("el('tabs').hidden && el('stage').hidden && !openSheets().length")
        for wrong in range(5):
            page.js(f"el('pinInput').value = '8{wrong}'; sendPin()")
        page.until("too many", "el('pinSend').disabled && / 0:[0-3][0-9]/.test(el('pinError').textContent)")
        self.look(page, "pp03-pin-wait")
        before = page.js("el('pinError').textContent")
        page.until("it counts", f"el('pinError').textContent !== {quoted(before)}")
        self.does("no pin")
        page.js("refresh()")
        page.until("back again", shown("#peopleView"))

    def join(self):
        first, second = self.first, self.second
        self.open(first, self.lang)
        first.until("the join page", shown("#joinView") + f" && document.documentElement.lang === '{self.lang}'")
        assert not first.js(shown("#joinTonight")), "nobody is there yet"
        assert first.js("document.querySelector('.pp-tv').textContent === t('sofa.on_tv')") and first.js(shown(".pp-tv"))
        press(first, "#joinSend")
        self.text(first, "#joinError", "sofa.refused_empty")
        type_into(first, "#joinName", "Red, taped")
        press(first, "#joinSend")
        self.text(first, "#joinError", "sofa.refused_mic_name", "Red, taped")
        type_into(first, "#joinName", self.one)
        self.offline(first, lambda: press(first, "#joinSend"), "#joinError")
        # The covers of the songs: twelve artists, whose list the page has asked for anyway
        first.js("const queen = charts.get('queen') || ['queen', '', '', 0, 0, 0, 0, 0, null, false, 'queen'];"
                 " library = [...Array(12)].map((_, i) => queen.with(2, 'Artist ' + i)); wallSongs = null; showWall().then(() => library = null)")
        first.until("covers behind it", "document.querySelectorAll('#ppWall img').length > 5")
        self.look(first, "pp04-join")
        first.js("el('joinName').focus()")
        first.send("Input.dispatchKeyEvent", {"type": "keyDown", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "text": "\r"})
        first.until("joined", f"state.me === {quoted(self.one)} && " + shown("#songsView") + " && !el('tabs').hidden")

        # Another phone: a name with a phone asks, one without does not, and one that got a phone meanwhile asks too
        self.check.api("singers", action="add", name=self.two)
        self.check.api("mics", action="take", mic=1, name=self.one)
        self.open(second, self.lang)
        second.until("tonight's names", "document.querySelectorAll('#joinNames button').length === 2")
        assert second.js("document.querySelector('#joinNames .mb.striped') !== null"), "the microphone of a name, with its mark"
        self.look(second, "pp05-join-names")
        second.js(f"claim({quoted(self.one)}, false)")
        second.until("the question", shown("#claimSheet"))
        self.text(second, "#claimHint", "sofa.claim_phone", self.one)
        self.offline(second, lambda: press(second, "#claimYes"), "#claimError")
        self.look(second, "pp06-claim")
        press(second, "#claimNo")
        second.until("no", f"!{shown('#claimSheet')}")
        # Typed: on the list only
        type_into(second, "#joinName", self.two)
        # Taken only a moment ago: the list here does not have it yet
        second.js(f"state.singers = state.singers.filter(one => one.name !== {quoted(self.two)}), join()")
        second.until("the question", shown("#claimSheet"))
        self.text(second, "#claimHint", "sofa.claim_listed", self.two)
        self.text(second, "#joinError", "sofa.refused_taken", self.two)
        # The focus is not lost: another name is typed, or the button was meant
        press(second, "#claimNo")
        assert second.js("document.activeElement.id") == "joinName"
        press(second, "#joinSend")
        second.until("the question", shown("#claimSheet"))
        second.send("Input.dispatchKeyEvent", {"type": "keyDown", "key": "Escape", "code": "Escape", "windowsVirtualKeyCode": 27})
        second.until("closed", f"!{shown('#claimSheet')} && document.activeElement.id === 'joinSend'")
        press(second, "#joinSend")
        second.until("the question", shown("#claimSheet"))
        press(second, "#claimYes")
        second.until("claimed", f"state.me === {quoted(self.two)}")
        # Gone meanwhile
        second.js("claim('Nobody', true)")
        self.text(second, "#joinError", "sofa.refused_unknown", "Nobody")

    def mics(self):
        first, second, check = self.first, self.second, self.check
        self.people(first)
        for slot, mark in ((1, "striped"), (2, "ring"), (3, "dotted")):
            assert first.js(f"document.querySelector({quoted(self.row(slot) + ' .mb')}).classList.contains('{mark}')"), slot
        self.about(first, 1, "sofa.me", self.one)
        self.about(first, 2, "sofa.mic_free")
        self.about(first, 4, "sofa.mic_off")
        assert first.js(f"document.querySelectorAll({quoted(self.row(4) + ' button')}).length") == 0, "nothing to do with one that is off"
        # A voice without a name, and somebody who sings now
        check.api("mics", action="pass", mic=3, to={"mic": 3})
        self.about(first, 3, "sofa.mic_unnamed")
        self.does("sing")
        first.js("refresh()")
        first.until("singing now", f"document.querySelector({quoted(self.row(1) + ' small')}).textContent"
                    f" === t('sofa.mic_singing', t('sofa.me', {quoted(self.one)}))")
        self.look(first, "pp07-people")
        first.js("scrollTo(0, 9999)")
        self.look(first, "pp08-people-end")

        # Take, by one tap
        self.offline(first, lambda: press(first, self.row(2) + " [data-mic]"), "#toastText")
        press(first, self.row(2) + " [data-mic]")
        first.until("mine", f"document.querySelector({quoted(self.row(2))}).dataset.holder === {quoted(self.one)}")
        assert self.mic(1)["holder"] is None, "one microphone each"

        # Give a free one: whoever has another puts it down
        press(first, self.row(1) + " [data-give]")
        first.until("who gets it", shown("#micSheet") + " && " + shown(f"#micPeople [data-singer='{self.one}'][data-moves=true]"))
        assert first.js(f"document.querySelector('#micPeople [data-singer=\"{self.two}\"]').dataset.moves") == "false"
        self.look(first, "pp09-give")
        # The sheet follows what others do meanwhile
        check.api("mics", action="take", mic=1, name=self.two)
        first.js("refresh()")
        first.until("Tomek holds it now", f"!document.querySelector('#micPeople [data-singer=\"{self.two}\"]')")
        press(first, "#micOther")
        first.until("a new name", shown("#micName") + " && document.activeElement === el('micName')")
        press(first, "#micSave")
        self.text(first, "#micError", "sofa.refused_empty")
        type_into(first, "#micName", "Red, taped")
        press(first, "#micSave")
        self.text(first, "#micError", "sofa.refused_mic_name", "Red, taped")
        type_into(first, "#micName", self.guest)
        first.js("refresh()")
        assert first.js("el('micName').value") == self.guest, "typing survives a refresh"
        assert not first.js("el('micError').textContent"), "a refusal of the name before is gone"
        self.look(first, "pp10-give-new-name")
        self.offline(first, lambda: press(first, "#micSave"), "#micError")
        press(first, "#micSave")
        first.until("given", f"!{shown('#micSheet')} && document.querySelector({quoted(self.row(1))}).dataset.holder === {quoted(self.guest)}")
        # Pass a held one on
        press(first, self.row(1) + " [data-mic]")
        press(first, f"#micPeople [data-singer='{self.two}']")
        second.until("the other phone knows", f"refresh().then(() => micOf(1).holder === {quoted(self.two)})")
        first.until("passed", f"!{shown('#micSheet')} && micOf(1).holder === {quoted(self.two)}")
        # To somebody who has just gone: refused in the sheet
        press(first, self.row(1) + " [data-mic]")
        first.until("who gets it", shown(f"#micPeople [data-singer='{self.guest}']"))
        check.api("singers", action="remove", name=self.guest)
        first.js(f"micCommand({{ action:'pass', mic:1, to:{{ name:{quoted(self.guest)} }} }})")
        self.text(first, "#micError", "sofa.queue_unknown_singer", self.guest)
        # Escape closes, and the button it was opened with has the focus again
        first.send("Input.dispatchKeyEvent", {"type": "keyDown", "key": "Escape", "code": "Escape", "windowsVirtualKeyCode": 27})
        first.until("closed", f"!{shown('#micSheet')} && document.activeElement.dataset.mic === '1'")

    def voice(self):
        first, check = self.first, self.check
        press(first, self.row(3) + " [data-mic]")
        first.until("who is that", shown("#micSheet") + " && " + shown("#micName"))
        self.text(first, "#micAbout", "sofa.voice_heard", first.js("micName(micOf(3))"))
        self.text(first, f"#micPeople [data-singer='{self.one}']", "sofa.its_me")
        self.look(first, "pp11-name-a-voice")
        press(first, "#micClose")
        first.until("left as it is", f"!{shown('#micSheet')}")
        assert self.mic(3)["unnamedVoice"]
        press(first, self.row(3) + " [data-mic]")
        press(first, f"#micPeople [data-singer='{self.one}']")
        first.until("it is me", f"micOf(3).holder === {quoted(self.one)} && !{shown('#micSheet')}")
        # Named by somebody else a moment before
        check.api("mics", action="pass", mic=3, to={"mic": 3})
        first.js("refresh()")
        first.until("a voice again", "micOf(3).unnamedVoice")
        press(first, self.row(3) + " [data-mic]")
        check.api("mics", action="name", mic=3, name=self.guest)
        type_into(first, "#micName", "Ewa")
        first.js("micNamed('Ewa')")
        self.text(first, "#micError", "sofa.mic_named")
        # Switched off on the TV: the sheet goes
        press(first, "#micClose")
        press(first, self.row(3) + " [data-mic]")
        first.until("open", shown("#micSheet"))
        self.does("off")
        first.js("refresh()")
        first.until("it goes with the microphone", f"!{shown('#micSheet')} && document.querySelector({quoted(self.row(3))}).classList.contains('idle')")
        self.does("on")
        first.js("micCommand({ action:'take', mic:4, name:state.me })")
        self.text(first, "#toastText", "sofa.queue_unknown_mic", "4")

    def names(self):
        first, second, check = self.first, self.second, self.check
        first.js("refresh()")
        # Somebody without a phone
        press(first, "#addSinger")
        assert first.js("!el('sheetAdd').hidden && el('sheetOut').hidden")
        press(first, "#sheetSave")
        self.text(first, "#sheetError", "sofa.refused_empty")
        type_into(first, "#sheetName", self.one.upper())
        press(first, "#sheetSave")
        self.text(first, "#sheetError", "sofa.refused_taken", self.one.upper())
        type_into(first, "#sheetName", LONG)
        self.look(first, "pp12-add")
        self.offline(first, lambda: press(first, "#sheetSave"), "#sheetError")
        press(first, "#sheetSave")
        first.until("added", f"!{shown('#sheet')} && " + shown(f"#singers [data-singer='{LONG}'][data-phone=false]"))
        self.text(first, f"#singers [data-singer='{LONG}'] small", "sofa.no_phone")
        # Long names everywhere
        check.api("mics", action="take", mic=3, name=LONG)
        first.js("refresh()")
        first.until("it holds one", f"micOf(3).holder === {quoted(LONG)}")
        self.look(first, "pp13-long-name")
        press(first, self.row(1) + " [data-mic]")
        self.look(first, "pp14-long-name-pass")
        press(first, "#micSheet .hd .ib")
        press(first, f"#singers [data-singer='{LONG}']")
        self.text(first, "#sheetNote", "sofa.remove_hint", LONG)
        self.look(first, "pp15-rename-remove")
        type_into(first, "#sheetName", "Maria")
        press(first, "#sheetSave")
        first.until("renamed", shown("#singers [data-singer='Maria']"))
        # Gone before it was saved
        press(first, "#singers [data-singer='Maria']")
        check.api("singers", action="remove", name="Maria")
        type_into(first, "#sheetName", "Mary")
        press(first, "#sheetSave")
        self.text(first, "#sheetError", "sofa.refused_unknown", "Mary")
        press(first, "#sheetClose")
        # My own: no way to remove myself
        press(first, "#singers .me")
        self.text(first, "#sheetTitle", "sofa.change_my_name")
        assert first.js("el('sheetOut').hidden")
        type_into(first, "#sheetName", self.one + " B")
        press(first, "#sheetSave")
        first.until("my new name", f"state.me === {quoted(self.one + ' B')} && onPhone.get('sofa_name') === state.me")
        # Remove: that phone is asked for a name, without tabs and stage, and begins with the songs
        self.people(second)
        press(second, "#singers .me")
        second.until("in a sheet", shown("#sheet"))
        press(first, f"#singers [data-singer='{self.two}']")
        press(first, "#sheetRemove")
        first.until("removed", f"!state.singers.some(one => one.name === {quoted(self.two)})")
        second.js("refresh()")
        second.until("asked for a name", shown("#joinView") + " && !openSheets().length && el('tabs').hidden && el('stage').hidden")
        assert second.js("tab") == "songsView" and second.js("el('joinName').value") == self.two

    def silences(self):
        """One silent answer locks nothing for longer than the page waits for it."""
        first, second = self.first, self.second
        # A microphone: the row, the sheet
        first.js("refresh()")
        first.until("a free one", shown(self.row(2) + " [data-give]"))
        self.silent(first, lambda: first.js(f"document.querySelector({quoted(self.row(2) + ' [data-mic]')}).click()"), "micBusy", "#toastText")
        press(first, self.row(2) + " [data-give]")
        first.until("who gets it", shown("#micPeople [data-singer]"))
        self.silent(first, lambda: first.js("document.querySelector('#micPeople [data-singer]').click()"), "micBusy", "#micError")
        press(first, "#micSheet .hd .ib")
        # A name: added, but nobody heard of it
        press(first, "#addSinger")
        type_into(first, "#sheetName", self.two)
        self.silent(first, lambda: first.js("void saveSheet()"), "el('sheetSave').disabled", "#sheetError", is_done=True)
        first.until("it is there all the same", f"state.singers.some(one => one.name === {quoted(self.two)})")
        press(first, "#sheetClose")
        # The first page: a name of one's own, then one of tonight's, which was taken without an answer
        type_into(second, "#joinName", self.guest)
        self.silent(second, lambda: second.js("void join()"), "el('joinSend').disabled", "#joinError")
        type_into(second, "#joinName", self.two)
        press(second, "#joinSend")
        second.until("the question", shown("#claimSheet"))
        self.silent(second, lambda: second.js("el('claimYes').click()"), "claimBusy", "#claimError", is_done=True)
        second.until("in", f"state.me === {quoted(self.two)} && " + shown("#songsView") + " && !openSheets().length")
        self.check.api("singers", action="remove", name=self.two)
        second.js("refresh()")
        second.until("asked for a name", shown("#joinView"))

    def blocked_storage(self):
        """Even naming `localStorage` throws: the page goes on without it."""
        page, second = self.second, self.guest + " 2"
        script = page.send("Page.addScriptToEvaluateOnNewDocument", {"source":
            "for (const kind of ['localStorage', 'sessionStorage']) Object.defineProperty(window, kind, { get() { throw new DOMException('blocked', 'SecurityError'); } });"})
        page.go(self.check.base + "/")
        page.until("the join page", shown("#joinView"))
        type_into(page, "#joinName", second)
        press(page, "#joinSend")
        page.until("joined", f"state.me === {quoted(second)} && " + shown("#songsView"))
        self.people(page)
        page.send("Page.removeScriptToEvaluateOnNewDocument", {"identifier": script["identifier"]})

    def old_tab(self):
        """A tab name of the old page, kept by the browser."""
        page = self.first
        page.js("sessionStorage.setItem('sofa_tab', 'controlsView')")
        page.go(self.check.base + "/")
        page.until("the songs", shown("#songsView"))
        self.people(page)
        page.go(self.check.base + "/")
        page.until("the same page after a refresh", shown("#peopleView") + " && document.querySelectorAll('#mics .pp-slot').length === 4")
        # The way back
        press(page, "#peopleView .sub .ib")
        page.until("Tonight", shown("#homeView"))
        self.people(page)

    def end(self):
        self.check.api("evening", action="end")
        for page in (self.first, self.second):
            page.js("refresh()")
            page.until("a new evening", shown("#joinView") + " && !state.singers.length")

    def run(self):
        for part in (self.pin, self.join, self.mics, self.voice, self.names, self.silences, self.blocked_storage, self.old_tab, self.pin_wait, self.end):
            part()
            print(f"{self.lang}: {part.__name__} works", flush=True)


def main():
    args = arguments(pictures=True)
    check = Check(args)
    program = browser()
    if not program:
        print("no headless browser here: set SOFA_BROWSER", file=sys.stderr)
        return 2
    os.makedirs(args.pictures, exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as one, tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as two:
        phones = [Browser(program, one), Browser(program, two)]
        lang = None
        try:
            for page in phones:
                page.open_page()
                page.go(check.base + "/")
            for lang in [args.language] if args.language else NAMES:
                People(phones, check, lang, args.pictures).run()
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
