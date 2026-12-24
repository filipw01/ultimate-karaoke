#!/usr/bin/env python3
"""Tonight and what opens from it: the scores, the songs that were sung, making a song, Settings and the end of the evening, in a
real browser on a phone's screen.

    tonight_check.py <address of the tests' own songbook> <folder for the pictures> [--language pl]

Works against the test's own app only (tests/songbook/tonight_browser_tests.rs); states it does not have are put into its
answers on their way to the page (`BEND` and `REFUSE` of stage_check.py). Every tap is a real one at the button's place.
"""

import sys
sys.dont_write_bytecode = True
from phone_check import Check, arguments
from parts_check import mouse, place, press, tab
from sofa_check import Browser, browser, person, shown, type_into
from stage_check import BENT, CONTRAST, HEIGHT, TEXTS, WIDTH, Stage

import json
import os
import tempfile

# The answers of `HOLD`, a part of the server, wait until it is null again.
HELD = """
window.HOLD = null; { const go = window.fetch; window.fetch = async (path, how) => {
  while (HOLD && String(path).includes('/api/' + HOLD)) await new Promise(later => setTimeout(later, 10));
  return go(path, how); }; }
"""
PAGES = ["microphones", "sound", "game", "video", "songs", "online", "phones", "making", "language", "shortcuts", "log"]


class Tonight(Stage):
    def picture(self, name):
        """On a small phone, then on a large one; the checks of `Stage` on both."""
        super().picture(name)
        self.screen(412, 915)
        super().finger_sized(name)
        assert self.page.js("document.documentElement.scrollWidth") <= 412, name
        self.page.picture(os.path.join(self.pictures, f"{name}-{self.lang}-412.png"))
        self.screen(WIDTH, HEIGHT)

    def screen(self, width, height):
        self.page.send("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 2, "mobile": True})
        self.page.js("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")

    def legible(self, where):
        """Every text of a page on what is behind it: 4.5 to 1."""
        page = self.page
        page.js("scrollTo(0, 0)")
        texts = [one for one in page.js(TEXTS % json.dumps(where)) if one["y"] > 0 and one["y"] + one["h"] < page.js("el('dock').getBoundingClientRect().top")]
        page.js("void document.head.append(Object.assign(document.createElement('style'), { id:'noText', textContent:"
                f"'{where} * {{ color:transparent !important; }} {where} :is(.i, .mb, .cv), #toast {{ visibility:hidden !important; transition:none !important; }}' }}))")
        picture = page.send("Page.captureScreenshot", {"format": "png"})["data"]
        page.js("el('noText').remove()")
        found = page.js(CONTRAST % (json.dumps(texts), json.dumps(picture)))
        weak = [one for one in found if one[1] < 4.5]
        assert found and not weak, (where, weak)

    def indented(self, *selectors):
        """Texts begin where the page's other texts do, not at the edge of the screen."""
        for selector in selectors:
            left = self.page.js(f"(() => {{ const range = document.createRange(); range.selectNodeContents(document.querySelector({json.dumps(selector)})); return range.getBoundingClientRect().left; }})()")
            assert left >= 16, (selector, left)

    def words(self, key, *values):
        return self.page.js(f"t({json.dumps('sofa.' + key)}, ...{json.dumps(values)})")

    def texts(self, selector):
        return self.page.js(f"Array.from(document.querySelectorAll({json.dumps(selector)}), one => one.textContent)")

    def framed(self, view):
        """The tabs with "Tonight" lit, and the stage."""
        assert self.page.js(shown("#" + view) + " && " + shown("nav.tabs button[data-tab=homeView][aria-current=page]") + " && " + shown("#stage")), view

    def focused(self, expression):
        return self.page.js(f"document.activeElement === {expression}")

    def key(self, key, code):
        for kind in ("keyDown", "keyUp"):
            self.page.send("Input.dispatchKeyEvent", {"type": kind, "key": key, "code": key, "windowsVirtualKeyCode": code,
                                                      **({"text": "\r"} if key == "Enter" and kind == "keyDown" else {})})

    def calm(self):
        """Rows that have just moved take no tap for a moment."""
        self.page.until("the rows can be tapped", "el('homeView').style.pointerEvents === ''")

    # ── Tonight ──
    def home(self):
        page = self.page
        for name in ("Tomek", "Bea"):
            self.check.api("singers", action="add", name=name)
        self.me = page.js("state.me")
        tab(page, "homeView")
        page.until("the scores", "document.querySelectorAll('#scores .ev-rank').length === 4")
        self.framed("homeView")
        names = self.texts("#scores .ev-nm b:first-child")
        assert names[0] == self.words("me", self.me) and set(names[1:]) == {"Bea", "Tomek", self.words("mic_n", 3)}, names
        assert page.js("document.querySelector('#scores .ev-rank').classList.contains('me')")
        points = page.js("tonight.singers.map(one => one.score)")
        assert points == sorted(points, reverse=True), points
        bars = page.js("Array.from(document.querySelectorAll('#scores .ev-bar'), one => one.getBoundingClientRect().width)")
        assert bars == sorted(bars, reverse=True) and bars[0] > 200, bars
        assert page.js("el('sungCount').textContent === counted('sofa.evening_songs', 3)")
        assert "3" in page.js("el('peopleNow').textContent"), "the free microphones"
        assert page.js("['peopleOpen', 'sungOpen', 'makeOpen', 'roomOpen', 'endEvening'].every(id => el(id).checkVisibility())")
        self.legible("#homeView")
        self.picture("e1-tonight")
        # Nobody sang yet
        self.bend("tonight", "it.singers = []; it.songs = []")
        page.js("refreshTonight()")
        page.until("no scores yet", shown("#noScores") + " && !document.querySelector('#scores .ev-rank') && !el('sungCount').textContent")
        self.picture("e2-nobody-sang")
        self.calm()
        press(page, "#sungOpen")
        page.until("nothing sung", shown("#noSung") + " && el('noSung').textContent === t('sofa.no_scores')")
        press(page, "#sungView .sub button")
        self.bend("tonight")
        page.js("refreshTonight()")
        # Nothing to end, and nothing free
        self.bend("state", "it.canEnd = false; it.mics.forEach(one => { if (one.usable) one.holder = 'Bea'; })")
        page.until("nothing to end", "!" + shown("#endEvening") + " && el('peopleNow').textContent === t('sofa.mics_taken')")
        self.bend("state")
        page.until("something to end", shown("#endEvening"))

    def late(self):
        """The scores of a slow TV push no row away from under a finger."""
        page = self.page
        sheet, ranks = shown("#eveningSheet"), "document.querySelectorAll('.ev-rank').length"
        def fresh():
            page.js("inTab.set('sofa_tab', 'songsView')")
            page.go(self.check.base + "/")
            page.until("the songs", shown("#songsView"))
            page.js("HOLD = 'tonight'")
            press(page, "nav.tabs button[data-tab=homeView]")
        # They come soon: the rows wait for them
        fresh()
        assert not page.js(shown("#endEvening")), "a row that is about to move"
        page.js("HOLD = null")
        page.until("both at once", f"{ranks} === 4 && " + shown("#endEvening"))
        # They come late, while the finger is down: the row under it stays, and does what it says
        fresh()
        page.until("the rows without the scores", shown("#endEvening") + f" && {ranks} === 0", 5)
        at = place(page, "#endEvening")
        mouse(page, "mousePressed", at)
        page.js("HOLD = null")
        page.until("the answer", "tonight !== null")
        assert page.js(ranks) == 0, "drawn under the finger"
        mouse(page, "mouseReleased", at)
        page.until("the question", sheet)
        page.until("then the scores", f"{ranks} === 4")
        # What was on its way when the sheet opened does not close it
        page.js("Promise.all([refresh(), refreshControls(), refreshTonight()])")
        assert page.js(sheet), "an answer closed the sheet"
        press(page, "#eveningNo")
        # Opened again it waits for them again, and stays where it was scrolled to
        page.js("el('endEvening').scrollIntoView({ block:'center', behavior:'instant' })")
        place_was = page.js("scrollY")
        press(page, "nav.tabs button[data-tab=songsView]")
        page.js("HOLD = 'tonight'")
        press(page, "nav.tabs button[data-tab=homeView]")
        assert not page.js(shown("#endEvening")), "old scores: the rows may move"
        page.js("HOLD = null")
        page.until("the rows again", shown("#endEvening"))
        assert abs(page.js("scrollY") - place_was) < 2, (page.js("scrollY"), place_was)
        # They come between the look and the tap: the row that is there now is not meant
        met = page.js("""(() => {
          const was = tonight, meets = () => document.elementFromPoint(180, y)?.closest('#homeRows button')?.id || null;
          tonight = { singers:[], songs:[] }; showTonight(); scrollTo(0, 0); el('homeView').style.pointerEvents = '';
          const box = el('peopleOpen').getBoundingClientRect(), y = box.top + box.height / 2, before = meets();
          tonight = was; showTonight();
          return [before, meets(), box.top !== el('peopleOpen').getBoundingClientRect().top];
        })()""")
        assert met == ["peopleOpen", None, True], met
        self.calm()
        press(page, "#endEvening")
        page.until("the question again", sheet)
        press(page, "#eveningNo")

    # ── Sung tonight ──
    def sung(self):
        page = self.page
        press(page, "#sungOpen")
        page.until("the songs", "document.querySelectorAll('#sungSongs .song').length === 3")
        self.framed("sungView")
        assert self.focused("document.querySelector('#sungView .sub button')")
        rows = page.js("Array.from(document.querySelectorAll('#sungSongs .song'), row => [row.querySelector('b').textContent,"
                       " row.querySelector('.ev-pts').textContent, Boolean(row.querySelector('.add')), Boolean(row.querySelector('button.open'))])")
        assert [row[0] for row in rows] == ["A Song That Is Gone", "Nie pytaj nas <b>\"'&", "Waterloo"], rows
        # The song that left the library stays, and cannot be sung again
        assert [row[2:] for row in rows] == [[False, False], [True, True], [True, True]], rows
        assert "Bea" in rows[0][1] and self.words("me", self.me) in rows[1][1] and "Tomek" in rows[1][1], rows
        assert self.words("mic_n", 3) in rows[2][1], "who sang without a name is their microphone"
        self.legible("#sungView")
        self.picture("e3-sung")
        # Again, at once; the tick outlives a look at the scores
        before = len(self.check.queue())
        press(page, "#sungSongs .song:last-child .add")
        page.until("added", shown("#sungSongs .song:last-child .add.done") + " && el('toast').classList.contains('show')")
        assert [row["title"] for row in self.check.queue()][before:] == ["Waterloo"]
        page.js("refreshTonight().then(refresh)")
        assert page.js(shown("#sungSongs .song:last-child .add.done")), "the tick went"
        self.picture("e4-again")
        press(page, "#toastDo")
        page.until("taken back", f"refreshControls().then(() => controls.queue.length === {before})")
        # Its sheet, to choose who and when
        press(page, "#sungSongs .song:last-child button.open")
        page.until("its sheet", shown("#songSheet"))
        page.js("closeSong()")
        # Only mine: my points in each, and my part of the duet
        press(page, "#sungWho button:last-child")
        page.until("only mine", "document.querySelectorAll('#sungSongs .song').length === 2")
        assert page.js("Array.from(document.querySelectorAll('#sungWho button'), one => one.getAttribute('aria-pressed'))") == ["false", "true"]
        duet, solo = page.js("Array.from(document.querySelectorAll('#sungSongs .song'), row => [row.querySelector('small').textContent, row.querySelector('.part')?.textContent])")
        names = page.js("charts.get('duet')[8]")
        assert duet == [page.js("t('sofa.song_points', number(6200), 62)"), names[1]], duet
        assert solo == [page.js("t('sofa.song_points', number(8410), 84)"), None], solo
        assert self.texts("#sungSongs .song:last-child .tx") == ["Waterloo" + solo[0]], "nothing else in the row"
        self.picture("e5-only-mine")
        self.bend("tonight", "for (const song of it.songs) song.singers = song.singers.filter(one => one.name !== state.me)")
        page.js("refreshTonight()")
        page.until("not sung yet", "el('noSung').textContent === t('sofa.none_mine') && " + shown("#noSung"))
        self.bend("tonight")
        page.js("refreshTonight()")
        press(page, "#sungWho button:first-child")
        page.until("everybody's", "document.querySelectorAll('#sungSongs .song').length === 3")
        press(page, "#sungView .sub button")
        page.until("Tonight", shown("#homeView"))

    # ── Making a song: what making_check.py does not see ──
    def make(self):
        page = self.page
        row = "el('makeNow').textContent"
        # From the search in Songs, with its words
        tab(page, "songsView")
        type_into(page, "#search", "nowhere at all")
        page.until("not here", shown("#makeLink"))
        press(page, "#makeLink")
        page.until("the words came along", "el('makeQuery').value === 'nowhere at all'")
        self.framed("makeView")
        self.bend("make", "if (Array.isArray(it)) it.length = 0")
        press(page, "#makeFind")
        page.until("nothing found", "el('makeEmpty').textContent === t('sofa.make_empty')")
        assert not page.js(shown("#makeStart"))
        self.legible("#makeView")
        self.picture("m1-search")
        page.js("showMake()")
        assert page.js("el('makeEmpty').textContent"), "it stays on the page"
        type_into(page, "#makeQuery", "nowhere at all, again")
        assert not page.js("el('makeEmpty').textContent"), "other words"
        self.bend("make")
        for code in ("busy", "later"):
            page.js(f"void (REFUSE.make = [409, {{ code:'{code}' }}])")
            press(page, "#makeFind")
            page.until(code, f"el('makeError').textContent === t('sofa.make_{code}')")
        type_into(page, "#makeQuery", "nowhere at all")
        assert not page.js("el('makeError').textContent"), "said of the last words"
        page.js("void (REFUSE.make = null)")
        press(page, "#makeClear")
        assert page.js("el('makeQuery').value") == "" and self.focused("el('makeQuery')")
        press(page, "#makeClose")
        page.until("back where it was opened", shown("#songsView"))
        page.js("clearSearch?.()")
        # Several videos: another one is chosen; pasted words are needed when they were promised
        tab(page, "homeView")
        press(page, "#makeOpen")
        self.bend("make", "if (Array.isArray(it)) it.push({ source:'fixture', title:'ABBA - Waterloo (Official Video with a rather long title)', durationSec:165 })")
        type_into(page, "#makeQuery", "why waiting")
        self.key("Enter", 13)
        page.until("two videos", "document.querySelectorAll('#videos [role=radio]').length === 2")
        assert page.js("Array.from(document.querySelectorAll('#videos [role=radio]'), one => one.getAttribute('aria-checked'))") == ["true", "false"]
        press(page, "#videos [role=radio]:last-child")
        page.until("the other one", "source === 'fixture' && document.querySelector('#videos [role=radio]:last-child').getAttribute('aria-checked') === 'true'")
        self.legible("#makeView")
        page.js("el('makeStart').scrollIntoView({ block:'end' })")
        self.picture("m2-chosen")
        self.bend("make")
        press(page, "#wordsFrom button:last-child")
        press(page, "#makeStart")
        assert self.focused("el('makeWords')"), "the words were promised"
        type_into(page, "#makeWords", "La la la")
        press(page, "#makeStart")
        page.until("being made", "document.querySelectorAll('#makeProgress .ev-stp').length === 5")
        assert self.sent("make", "start")[-1]["words"] == "La la la"
        assert page.js("Array.from(document.querySelectorAll('.ev-stp'), one => one.getAttribute('aria-checked'))") == ["true"] * 3 + ["false"] * 2
        assert page.js("document.querySelector('#makeProgress p').textContent === counted('sofa.make_eta', 3)")
        self.legible("#makeView")
        self.picture("m3-making")
        press(page, "#makeClose")
        page.until("in its row", f"{row} === t('sofa.make_row_left', 'Home Song', 3)")
        self.picture("m4-row")
        # Found again after the page was closed
        page.go(self.check.base + "/")
        page.until("Tonight again", shown("#homeView"))
        page.until("in its row again", f"{row} === t('sofa.make_row_left', 'Home Song', 3)")
        # Ready
        self.bend("make", "it.step = 'queued'; it.remainingSec = null")
        page.until("in the queue", f"checkJob().then(() => {row} === 'Home Song · ' + t('sofa.make_queued'))")
        press(page, "#makeOpen")
        page.until("ready", shown("#makeProgress[data-step=queued]") + " && " + shown("#makeForm"))
        self.picture("m5-ready")
        self.bend("make")
        # Who sings is changed while the order is still on its way: the TV has it all the same
        self.order("why waiting")
        page.js("openMakers()")
        press(page, person("Tomek") + " .pick")
        page.until("kept", "lastJob?.singers.length === 2 && lastJob.singers.every(one => one.name !== 'Tomek')")
        press(page, "#whoClose")
        press(page, "#makeStop")
        page.until("stopped", shown("#makeProgress[data-step=stopped]"))
        # Who sings is changed at the moment it is ready
        self.order("fixture words")
        page.until("being made", shown("#makeStop"))
        press(page, "#makeWho")
        page.until("who sings", shown("#whoSheet"))
        self.bend("make", "if (it.step) it.step = 'queued'")
        press(page, person("Bea") + " .pick")
        page.until("too late here", "el('toastText').textContent === t('sofa.singers_in_queue')")
        press(page, "#whoClose")
        self.bend("make")
        page.until("the search again", shown("#makeForm"))
        # A message goes with what it was about: to another page, or on to the next song
        told, is_told = "toast(t('sofa.singers_in_queue'))", "el('toast').classList.contains('show')"
        page.js(told)
        press(page, "#makeClose")
        assert not page.js(is_told), "a message of the page before"
        press(page, "#makeOpen")
        page.js("toast('one with a button', { label:'Undo', act() {} })")
        press(page, "#makeClose")
        assert page.js(is_told), "Undo is there for its time"
        press(page, "#makeOpen")
        page.js(told)
        type_into(page, "#makeQuery", "fixture")
        press(page, "#makeFind")
        page.until("the next search", "!makingRequest")
        assert not page.js(is_told), "a message of the song before"
        # One request at a time
        type_into(page, "#makeQuery", "fixture twice")
        assert page.js("(() => { const before = SENT.length; findVideo(); findVideo(); return [SENT.length - before, el('makeFind').disabled]; })()") == [1, True]
        page.until("answered", "!makingRequest")
        # Somebody who sings it has left
        page.js("void (REFUSE.make = [409, { code:'singers', message:'unknown_singer|Bea' }])")
        press(page, "#makeStart")
        page.until("why", "el('makeError').textContent.includes('Bea') && !el('makeError').textContent.includes('{0}')")
        page.js("void (REFUSE.make = null)")
        # The TV was started anew: the job is gone
        self.order("fixture words")
        page.until("being made", shown("#makeStop"))
        page.js("void (REFUSE.make = [409, { code:'gone' }])")
        page.until("gone", "checkJob().then(() => el('makeError').textContent === t('sofa.make_gone'))")
        assert page.js(shown("#makeForm")) and not page.js(shown("#makeStop"))
        page.js("void (REFUSE.make = null)")
        # Failed, and waiting: on its page and in its row
        for why, key in (("removed", "make_row_failed"), ("waiting", "make_row_waits")):
            self.order(f"why {why}")
            page.until(why, shown("#makeWhy"))
            self.legible("#makeView")
            self.picture(f"m6-{why}")
            press(page, "#makeClose")
            page.until("its row", f"{row} === t('sofa.{key}', 'Home Song')")
            press(page, "#makeOpen")
            page.until("its page", shown("#makeWhy"))
            press(page, "#makeOther" if why == "removed" else "#makeStop")
        page.until("stopped", shown("#makeProgress[data-step=stopped]"))
        self.picture("m7-stopped")
        press(page, "#makeClose")

    def order(self, query):
        type_into(self.page, "#makeQuery", query)
        press(self.page, "#makeFind")
        self.page.until("a video", shown("#makeStart"))
        press(self.page, "#makeStart")

    # ── Settings ──
    def setting(self, row, inside=""):
        return f"#roomBody [data-setting='{row}'] {inside}".strip()

    def open_settings(self, page_name):
        press(self.page, f"#roomBody [data-page={page_name}]")
        self.page.until(page_name, f"roomPage === '{page_name}' && !document.querySelector('#roomBody [data-page]')")

    def back(self):
        press(self.page, "#roomBack")
        self.page.until("the list", "!roomBusy && document.querySelectorAll('#roomBody [data-page]').length === 11")

    def changed(self, row):
        """What the page asked the TV for."""
        return [body["value"] for body in self.sent("room", "change") if body["id"] == row]

    def settings(self):
        page = self.page
        press(page, "#roomOpen")
        page.until("the list", "document.querySelectorAll('#roomBody [data-page]').length === 11")
        self.framed("roomView")
        assert page.js("Array.from(document.querySelectorAll('#roomBody [data-page]'), one => one.dataset.page)") == PAGES
        assert page.js(shown("#langRow")), "the phone's own language"
        self.legible("#roomView")
        self.picture("r1-settings")
        for name in PAGES:
            self.open_settings(name)
            assert page.js("el('roomTitle').textContent") == self.words("room_" + name) and not page.js(shown("#langRow"))
            assert page.js("document.querySelectorAll('#roomBody [data-setting]').length") > 0
            self.legible("#roomView")
            self.picture(f"r2-{name}")
            self.back()
        self.microphones()
        self.sound()
        # A page of one switch, and the TV's own language
        self.open_settings("game")
        press(page, self.setting("hide_notes", ".sw"))
        page.until("switched", f"!roomBusy && document.querySelector({json.dumps(self.setting('hide_notes', '.sw'))}).getAttribute('aria-pressed') === 'true'")
        assert self.changed("hide_notes") == [True]
        assert page.js(f"document.querySelector({json.dumps(self.setting('hide_words', 'small'))}).textContent === t('sofa.hide_' + document.querySelector({json.dumps(self.setting('hide_words', 'input'))}).value)")
        self.back()
        self.refused()
        self.every_row()
        page.js("void (REFUSE.room = [409, { code:'busy' }])")
        press(page, "#roomTv")
        page.until("not in a song", "!roomBusy && el('roomError').textContent === t('sofa.room_busy')")
        page.js("void (REFUSE.room = null)")
        press(page, "#roomTv")
        page.until("open on the TV", "el('toastText').textContent === t('sofa.room_tv_open')")
        # The phone's language, from here
        other = "pl" if self.lang == "en" else "en"
        for lang in (other, self.lang):
            page.js(f"el('langPick').value = '{lang}'; el('langPick').dispatchEvent(new Event('change', {{ bubbles:true }}))")
            page.until(lang, f"document.documentElement.lang === '{lang}' && el('roomTitle').textContent === t('sofa.room')")
        press(page, "#roomBack")
        page.until("Tonight", shown("#homeView"))

    def microphones(self):
        page = self.page
        self.open_settings("microphones")
        assert page.js("document.querySelectorAll('.ev-mics [data-slot]').length") == 4 and page.js(shown("[data-setting='1.room_mic_name']"))
        assert page.js(shown("[data-setting=room_default]")), "the difficulty of whoever has none of their own"
        press(page, ".ev-mics [data-slot='2']")
        page.until("microphone 2", shown("[data-setting='2.room_mic_name']") + " && !" + shown("[data-setting='1.room_mic_name']"))
        # The name: kept with Save, and only when it differs
        name = self.setting("2.room_mic_name", "input")
        assert not page.js(shown(self.setting("2.room_mic_name", "button")))
        type_into(page, name, "Gold")
        press(page, self.setting("2.room_mic_name", "button"))
        page.until("named", "!roomBusy && refresh().then(() => document.querySelector(\".ev-mics [data-slot='2']\").textContent === 'Gold' || (drawRoom(), false))")
        assert self.changed("2.room_mic_name") == ["Gold"] and page.js("roomSlot") == "2", "it stays on this microphone"
        # Colour and mark
        press(page, self.setting("2.room_color", "[aria-label='" + self.words("room_color_green") + "']"))
        page.until("green", f"!roomBusy && document.querySelector({json.dumps(self.setting('2.room_color', '[aria-checked=true]'))}).getAttribute('aria-label') === t('sofa.room_color_green')")
        mark = json.dumps(self.setting("2.room_mark", "select"))
        page.js(f"(one => {{ one.value = 'ring'; one.dispatchEvent(new Event('change')); }})(document.querySelector({mark}))")
        page.until("a ring", f"!roomBusy && document.querySelector({mark}).value === 'ring'")
        assert self.changed("2.room_color") == ["green"] and self.changed("2.room_mark") == ["ring"]
        # What the TV cannot do now is shown, and cannot be pressed
        assert page.js(f"document.querySelector({json.dumps(self.setting('2.room_mics_side', 'select'))}).disabled")
        assert page.js(f"document.querySelector({json.dumps(self.setting('2.room_mics_calibrate', 'button'))}).disabled")
        # "Forget it" asks once more, and forgets that it asked
        forget = self.setting("2.room_mics_forget", "button")
        press(page, forget)
        page.until("asked again", f"document.querySelector({json.dumps(forget)}).textContent === t('sofa.room_confirm')")
        assert not self.changed("2.room_mics_forget")
        self.picture("r3-confirm")
        page.until("not for ever", f"document.querySelector({json.dumps(forget)}).textContent === t('sofa.room_mics_forget')", 8)
        press(page, forget)
        press(page, forget)
        page.until("forgotten", "!roomBusy && SENT.some(one => one[1].id === '2.room_mics_forget')")
        off = self.setting("2.room_mics_off_tonight", "button")
        press(page, off)
        page.until("off for tonight", f"!roomBusy && document.querySelector({json.dumps(off)}).getAttribute('aria-pressed') === 'true'")
        self.back()

    def sound(self):
        page = self.page
        self.open_settings("sound")
        row = "vol_music"
        less, more, line = (self.setting(row, one) for one in (".step:first-child", ".step:last-child", "input"))
        value = f"Number(document.querySelector({json.dumps(line)}).value)"
        text = f"document.querySelector({json.dumps(self.setting(row, 'small'))}).textContent"
        assert page.js(value) == 70 and page.js(text) == "70 %"
        # Fast taps all count, while the TV still answers the first; the focus stays
        for _ in range(3):
            press(page, more)
        page.until("three more", f"!roomBusy && {value} === 73 && {text} === '73 %'")
        assert self.changed(row)[-1] == 73, self.changed(row)
        press(page, less)
        page.until("one less", f"!roomBusy && {value} === 72")
        page.js(f"document.querySelector({json.dumps(more)}).focus()")
        self.key("Enter", 13)
        page.until("with the keyboard", f"!roomBusy && {value} === 73")
        assert self.focused(f"document.querySelector({json.dumps(more)})")
        # Dragged: it follows the finger, and is sent once
        before = len(self.changed(row))
        at = place(page, line)
        mouse(page, "mousePressed", at)
        for part in (0.55, 0.65, 0.9):
            mouse(page, "mouseMoved", place(page, line, part))
        assert page.js(value) > 80 and len(self.changed(row)) == before, "a drag is not sent on the way"
        page.js("drawRoom()")
        assert page.js(value) > 80, "taken from under the finger"
        mouse(page, "mouseReleased", place(page, line, 0.9))
        page.until("sent", f"!roomBusy && SENT.filter(one => one[1].id === '{row}').length === {before + 1}")
        assert self.changed(row)[-1] == page.js(value)
        assert page.js(f"document.querySelector({json.dumps(line)}).getAttribute('aria-valuetext')") == page.js(text)
        # Nothing to press at the end of a line
        last = [self.setting("room_between", one) for one in (".step:first-child", ".step:last-child")]
        assert page.js(f"{json.dumps(last)}.map(one => document.querySelector(one).disabled)") == [True, False]
        self.back()

    def every_row(self):
        """Each row of each page, used once as its kind is used: the TV is asked for just that, and takes it."""
        page, used = self.page, 0
        for name in PAGES:
            self.open_settings(name)
            for row, kind in page.js("Array.from(document.querySelectorAll('#roomBody [data-kind]'), one => [one.dataset.setting || one.parentNode.dataset.setting, one.dataset.kind])"):
                box = self.setting(row)
                if kind == "info" or page.js(f"document.querySelector({json.dumps(box)}).querySelector('button:not(.step), select, input')?.disabled"):
                    continue
                before = len(self.changed(row))
                if kind == "slider":
                    end = page.js(f"document.querySelector({json.dumps(box + ' .step:last-child')}).disabled")
                    press(page, f"{box} .step:{'first' if end else 'last'}-child")
                elif kind == "select" and page.js(f"!document.querySelector({json.dumps(box + ' select')})"):
                    press(page, box + " [aria-checked=false]")
                elif kind == "select":
                    page.js(f"(one => {{ one.selectedIndex = (one.selectedIndex + 1) % one.options.length; one.dispatchEvent(new Event('change')); }})(document.querySelector({json.dumps(box + ' select')}))")
                elif kind == "text":
                    type_into(page, box + " input", "Silver")
                    press(page, box + " button")
                elif kind == "switch":
                    press(page, box + " button")
                else:
                    press(page, box + " button")
                    if page.js("roomAsked !== null"):
                        press(page, box + " button")
                page.until(f"{name}, {row}", f"!roomBusy && !roomChanges.size && !el('roomError').textContent && SENT.filter(one => one[1].id === {json.dumps(row)}).length === {before + 1}")
                used += 1
            self.back()
        assert used >= 28, used

    def refused(self):
        """The TV says no: why, and what it really has."""
        page = self.page
        self.open_settings("sound")
        switch = self.setting("room_hold", ".sw")
        for code in ("busy", "changed", "failed", "later"):
            page.js(f"""void (REFUSE.room = null, window.realFetch ||= window.fetch, window.fetch = (path, how) => String(how?.body).includes('"change"')
                ? Promise.resolve(new Response('{{"code":"{code}"}}', {{ status:409 }})) : realFetch(path, how))""")
            press(page, switch)
            page.until(code, f"!roomBusy && el('roomError').textContent === t('sofa.room_{code}') && document.querySelector({json.dumps(switch)}).getAttribute('aria-pressed') === 'false'")
        self.indented("#roomError", "#roomBody b")
        self.picture("r4-refused")
        page.js("void (window.fetch = (path, how) => String(how?.body).includes('\"change\"') ? Promise.reject(new TypeError('no answer')) : realFetch(path, how))")
        press(page, switch)
        page.until("no answer", f"!roomBusy && el('roomError').textContent === t('sofa.not_known')")
        page.js("void (window.fetch = realFetch)")
        self.back()
        self.open_settings("sound")
        assert page.js(f"document.querySelector({json.dumps(switch)}).getAttribute('aria-pressed')") == "false", "read again, it shows what the TV has"
        press(page, switch)
        page.until("done, and no error", f"!roomBusy && !el('roomError').textContent && document.querySelector({json.dumps(switch)}).getAttribute('aria-pressed') === 'true'")
        self.back()

    # ── The end ──
    def end(self):
        page = self.page
        # Not in the middle of a song
        self.running()
        page.until("after this song", "el('endEvening').disabled && el('endNow').textContent === t('sofa.after_song')")
        self.picture("o1-in-a-song")
        self.bend("controls")
        page.until("it can end", "!el('endEvening').disabled && !el('endNow').textContent")
        press(page, "#endEvening")
        page.until("the question", shown("#eveningSheet"))
        self.picture("o2-question")
        self.key("Escape", 27)
        page.until("not yet", "!" + shown("#eveningSheet"))
        assert self.focused("el('endEvening')"), "back where it was"
        press(page, "#endEvening")
        press(page, "#eveningNo")
        press(page, "#endEvening")
        for code in ("in_song", "failed"):
            page.js(f"void (REFUSE.evening = [409, {{ code:'{code}' }}])")
            press(page, "#eveningEnd")
            page.until(code, f"el('eveningError').textContent === t('sofa.evening_{code}')")
        self.picture("o3-failed")
        page.js("void (REFUSE.evening = null)")
        self.bend("evening", "window.OVER = JSON.parse(JSON.stringify(it))")
        press(page, "#eveningEnd")
        page.until("the summary", shown("#overView") + " && " + self.focused_js("overTitle"))
        assert not page.js(shown("#tabs")) and not page.js(shown("#stage .open")), "nobody has a name: nothing to go to"
        best = page.js("el('overBest').textContent")
        assert page.js("number(8410)") in best and "Waterloo" in best and self.me in best, best
        assert self.texts("#overSingers b") == ["73 %", "70 %", "50 %", "41 %"]
        assert self.words("mic_n", 3) in page.js("el('overSingers').textContent")
        assert page.js("document.querySelectorAll('#overSongs .song').length") == 3 and not page.js("document.querySelector('#overSongs button')")
        self.legible("#overView")
        self.indented("#overTitle", "#overView > .lbl", "#overView > .lbl ~ .lbl", "#overSingers span")
        self.picture("o4-summary")
        page.js("refresh().then(refreshControls)")
        assert page.js(shown("#overView")) and page.js("state.me") is None, "the next look at the TV takes it away"
        # A long evening: "Close" stays at the bottom of the screen
        page.js("showOver({ ...OVER, songs:Array.from({ length:15 }, (_, i) => ({ ...OVER.songs[i % 3], startedAt:'at' + i })) })")
        for part in (0, 0.5, 1):
            low = page.js(f"""(() => {{ scrollTo(0, {part} * document.documentElement.scrollHeight);
                const box = el('eveningClose').getBoundingClientRect();
                return [innerHeight - box.bottom, el('eveningClose').contains(document.elementFromPoint(180, box.top + box.height / 2)), scrollY]; }})()""")
            assert 0 <= low[0] <= 24 and low[1] and (low[2] > 0) == (part > 0), (part, low)
            if part == 0.5:
                self.picture("o5-long-summary")
        # One tap, also before the TV's answer that nobody has a name
        page.js(f"state.me = {json.dumps(self.me)}; void (HOLD = 'state')")
        press(page, "#eveningClose")
        assert page.js(shown("#joinView") + " && !" + shown("#overView")), "a name is asked for at once"
        page.js("void (HOLD = null)")
        # Once more, without a song
        press(page, "#joinSend")
        page.until("joined", shown("#songsView"))
        tab(page, "homeView")
        press(page, "#endEvening")
        press(page, "#eveningEnd")
        page.until("nothing was sung", shown("#joinView") + " && el('toastText').textContent === t('sofa.evening_cleared')")
        assert not page.js(shown("#overView"))

    @staticmethod
    def focused_js(name):
        return f"document.activeElement === el('{name}')"

    def run(self):
        self.open()
        for part in (self.home, self.late, self.sung, self.make, self.settings, self.end):
            part()
            assert not self.page.js("ERRORS"), self.page.js("ERRORS")
            print(f"{self.lang}: {part.__name__} works", flush=True)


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
            page.send("Emulation.setDeviceMetricsOverride", {"width": WIDTH, "height": HEIGHT, "deviceScaleFactor": 2, "mobile": True})
            page.send("Page.addScriptToEvaluateOnNewDocument", {"source": BENT + HELD})
            Tonight(page, Check(args), lang, args.pictures).run()
        except Exception:
            page.picture(os.path.join(args.pictures, f"failed-tonight-{lang}.png"))
            print("errors in the page:", page.js("window.ERRORS"), file=sys.stderr)
            raise
        finally:
            page.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
