#!/usr/bin/env python3
"""The stage of the phone page: the song on the TV and the next one, on every page of it, in a real browser on a phone's screen.

    stage_check.py <address of the tests' own songbook> <folder for the pictures> [--language pl]

A song is chosen, started, taken back, started again, sung, rated, and the next one started without changing a tab. Then what
must hold in every state: buttons that are held, the time line, a refresh under a finger or an open sheet, "Is Blue yours?" over
everything, nobody without a microphone unnoticed, refusals, blocked storage, few covers at a time, text that can be read
on a white cover, and buttons as large as a finger. Works against the test's own app only (tests/songbook/fake_app.rs, songs that
are sung through); states it does not have are put into its answers on their way to the page (`BEND`).
"""

import sys
sys.dont_write_bytecode = True
from phone_check import Check, arguments, wait_for
from parts_check import mouse, place, press
from sofa_check import Browser, browser, fits, open_stage, open_who, person, pick_song, settled, shown, stage, type_into

import json
import os
import tempfile
import time

NAMES = {"en": "Ania", "pl": "Ola"}
WIDTH, HEIGHT = 360, 640
# Before the page's own scripts: answers can be changed or refused, and what was sent is kept.
BENT = """
window.BEND = {}; window.REFUSE = {}; window.SENT = []; window.SLOW = {}; window.ERRORS = [];
addEventListener('error', event => ERRORS.push(event.message));
addEventListener('unhandledrejection', event => ERRORS.push(String(event.reason)));
const real = window.fetch;
window.fetch = async (path, how) => {
  const name = String(path).match(/api\\/([a-z-]+)/)?.[1];
  if (how?.method === 'POST') {
    SENT.push([name, JSON.parse(typeof how.body === 'string' ? how.body : '{}')]);
    if (SLOW[name]) await new Promise(later => setTimeout(later, SLOW[name]));
    if (REFUSE[name] === 'offline') throw new TypeError('no connection');
    if (REFUSE[name]) return new Response(JSON.stringify(REFUSE[name][1]), { status:REFUSE[name][0] });
  }
  const answer = await real(path, how);
  if (!BEND[name] || !answer.ok) return answer;
  const data = await answer.json();
  BEND[name](data);
  return new Response(JSON.stringify(data), { status:200 });
};
"""
# As a strict browser does it: even the name throws.
BLOCKED = """
for (const name of ['localStorage', 'sessionStorage'])
  Object.defineProperty(window, name, { get() { throw new DOMException('blocked', 'SecurityError'); } });
"""
# Text that is shown in `where`, with its colour and place; long text counts for its first line.
TEXTS = """(where => {
  const found = [], walk = document.createTreeWalker(document.querySelector(where), NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) {
    const text = walk.currentNode, box = text.parentElement;
    if (!text.data.trim() || !box.checkVisibility() || box.closest('.sr') || box.closest('button:disabled')) continue;
    const range = document.createRange(); range.selectNodeContents(text);
    const r = range.getClientRects()[0], over = box.getBoundingClientRect();
    if (r && r.width > 1) found.push({ text:text.data, colour:getComputedStyle(box).color, x:r.x, y:r.y, w:Math.min(r.right, over.right) - r.x, h:r.height });
  }
  return found;
})(%s)"""
# The least contrast of each text with the picture behind it, `picture`: the same screen without its text.
CONTRAST = """((async (texts, picture) => {
  const image = new Image(); image.src = 'data:image/png;base64,' + picture; await image.decode();
  const canvas = document.createElement('canvas'); [canvas.width, canvas.height] = [image.width, image.height];
  const draw = canvas.getContext('2d'); draw.drawImage(image, 0, 0);
  const by = image.width / innerWidth, light = ([r, g, b]) => [r, g, b].map(v => (v /= 255) <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4)
    .reduce((sum, v, i) => sum + v * [.2126, .7152, .0722][i], 0);
  return texts.map(one => {
    const [r, g, b, a = 1] = one.colour.match(/[\\d.]+/g).map(Number);
    const seen = draw.getImageData(one.x * by, one.y * by, Math.max(1, one.w * by), Math.max(1, one.h * by)).data;
    let least = 99;
    for (let i = 0; i < seen.length; i += 40) {
      const under = [seen[i], seen[i + 1], seen[i + 2]], text = light([r, g, b].map((v, k) => v * a + under[k] * (1 - a))), ground = light(under);
      least = Math.min(least, (Math.max(text, ground) + .05) / (Math.min(text, ground) + .05));
    }
    return [one.text, Math.round(least * 100) / 100];
  });
})(%s, %s))"""


# checkVisibility() takes a message that is faded out for one that is there
MESSAGE = "(getComputedStyle(el('toast')).visibility === 'visible')"

# A song waits on the stage
READY = ("it.playback = 'loaded'; it.title = 'Song'; it.artist = 'Somebody'; it.canPlay = "
         "true; it.onStage = { songId:'queen', entryId:'x' };")


class Stage:
    def __init__(self, page, check, lang, pictures):
        self.page, self.check, self.lang, self.pictures = page, check, lang, pictures
        self.singles, self.duets = check.songs()
        self.size, self.width = "", WIDTH

    def picture(self, name):
        fits(self.page, name, self.width)
        self.finger_sized(name)
        self.page.picture(os.path.join(self.pictures, f"{name}-{self.lang}{self.size}.png"))

    def screen(self, width, height):
        self.width = width
        self.size = "" if width == WIDTH else f"-{width}"
        self.page.send("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 2, "mobile": True})

    def finger_sized(self, where):
        small = self.page.js("""[...document.querySelectorAll('button, select, input, a')].filter(one => one.checkVisibility() && !one.closest('[inert]'))
            .map(one => [one.id || one.textContent.trim().slice(0, 20) || one.className, one.getBoundingClientRect()])
            .filter(([, box]) => box.width < 43.5 || box.height < 43.5).map(([name, box]) => `${name} ${Math.round(box.width)}x${Math.round(box.height)}`)""")
        assert not small, (where, small)

    def sent(self, name, action=None):
        return [body for path, body in self.page.js("SENT") if path == name and action in (None, body.get("action"))]

    def bend(self, name="state", code=None):
        """`code` changes each answer (`it`); None: as the app gives it."""
        self.page.js(f"void (BEND['{name}'] = {'null' if code is None else f'it => {{ {code} }}'})")
        self.page.js("Promise.all([refresh(), refreshControls()])")

    def open(self):
        page = self.page
        page.go(self.check.base + "/")
        page.js(f"localStorage.clear(); sessionStorage.clear(); localStorage.setItem('sofa_lang', '{self.lang}')")
        page.go(self.check.base + "/")
        page.until("the join view", shown("#joinView") + f" && document.documentElement.lang === '{self.lang}'")
        type_into(page, "#joinName", NAMES[self.lang])
        press(page, "#joinSend")
        page.until("the songs", shown("#songs .song"))

    def flow(self):
        """Chosen, started, taken back, started, sung, rated, and the next one started: no tab is touched."""
        page, check = self.page, self.check
        page.js("window.TABBED = 0; for (const one of document.querySelectorAll('nav.tabs button')) one.addEventListener('click', () => TABBED++)")
        first, second = (next(row for row in self.singles if row[1] == name) for name in ("Waterloo", "Africa"))
        stage(page, "empty")
        self.picture("s1-empty")
        for song in (first, second):
            pick_song(page, song)
            press(page, "#singLater")
            page.until("added", "!" + shown("#songSheet"))
        type_into(page, "#search", "")
        page.js("el('search').blur(); scrollTo(0, 0)")
        stage(page, "next")
        self.picture("s2-next")
        press(page, "#startNext")
        page.until("it counts down", shown("#cancelStart"))
        # The second tap of a double tap on Start takes nothing back. The moments are set here: the computer may be slow
        page.js("void (startTapped = performance.now())")
        press(page, "#cancelStart")
        assert not self.sent("control", "cancel-start"), "a double tap"
        self.picture("s3-cancel")
        # But no more than that: the stage has only just changed
        page.until("no double tap any more", "performance.now() - startTapped >= TWICE_MS")
        page.js("void (stageSince = performance.now())")
        press(page, "#cancelStart")
        stage(page, "next")
        again = [row["title"] for row in check.queue()]
        assert again == ["Waterloo", "Africa"], "it waits as the next one again"
        assert page.js("songToCome().title") == "Waterloo"
        # A start from another phone comes under a finger that means something else: there the stage's second counts
        check.api("control", action="sing-now", songId=check.queue()[0]["id"])
        page.until("it counts down", f"refreshControls().then(() => {shown('#cancelStart')})")
        page.js("void (stageSince = performance.now())")
        press(page, "#cancelStart")
        assert len(self.sent("control", "cancel-start")) == 1, "not meant"
        settled(page)
        press(page, "#cancelStart")
        stage(page, "next")
        assert len(self.sent("control", "cancel-start")) == 2 and [row["title"] for row in check.queue()] == again
        press(page, "#startNext")
        stage(page, "singing")
        self.picture("s4-singing")
        page.until("it can be rated", "stageKind() === 'rate'", 20)
        settled(page)
        for card, stars in (("rateLiked", 4), ("rateAccuracy", 5)):
            press(page, f"#{card} [data-stars='{stars}']")
        page.until("both kept", "refresh().then(() => state.rating.liked === 4 && state.rating.accuracy === 5)")
        self.picture("s5-rate")
        self.readable("rate")
        press(page, "#rateCard #startNext")
        page.until("the next one runs", "refreshControls().then(() => isRunning() && controls.title === 'Africa')")
        assert page.js("TABBED") == 0 and page.js("tab") == "songsView"
        page.until("and is over", "stageKind() === 'rate'", 20)

    def sung_tonight(self):
        """Under the queue, the covers of what was sung, the latest first; the heading leads to all of it."""
        page = self.page
        # The latest first, one of them sung twice, and one that is not in the library any more
        self.bend("tonight", "const one = it.songs[0], also = (songId, title, artist) => ({ ...one, songId, title, artist });"
                  " it.songs = [also('toto', 'Africa', 'Toto'), also('gone', 'Gone', 'Nobody'), one, also('toto', 'Africa', 'Toto')];")
        press(page, "nav.tabs button[data-tab=queueView]")
        covers = "[...document.querySelectorAll('#sungShelf .open')].map(one => one.getAttribute('aria-label'))"
        page.until("both songs", f"{covers}.length === 2")
        assert page.js(covers) == ["Africa · Toto", "Waterloo · ABBA"], page.js(covers)
        settled(page)
        self.picture("s15-sung-tonight")
        press(page, "#sungShelf .open")
        page.until("to sing it again", shown("#songSheet") + " && el('songTitle').textContent === 'Africa'")
        press(page, "#songClose")
        press(page, "#sungShelf .sh")
        page.until("all of it", shown("#sungView"))
        self.bend("tonight")
        press(page, "nav.tabs button[data-tab=songsView]")

    def rating(self):
        """The own stars come back, a refused one goes back, and the closed card stays closed."""
        page = self.page
        settled(page)
        press(page, "#rateLiked [data-stars='3']")
        page.until("kept", "refresh().then(() => state.rating.liked === 3)")
        page.go(self.check.base + "/")
        on = "document.querySelectorAll('#rateLiked button.on').length"
        page.until("the stars came back", shown("#rateLiked") + f" && {on} === 3")
        settled(page)
        page.js("void (REFUSE.rate = [409, {}])")
        press(page, "#rateLiked [data-stars='5']")
        page.until("back, and why", f"{on} === 3 && el('toastText').textContent === t('sofa.rate_closed')")
        page.js("void (REFUSE.rate = null)")
        press(page, "#rateClose")
        page.until("closed", "stageKind() !== 'rate'")
        page.go(self.check.base + "/")
        page.until("the stage", shown("#stage"))
        assert page.js("stageKind()") == "empty", "closed for good on this phone"

    def running(self, code=""):
        """A song that runs for as long as the check needs it."""
        self.bend("controls", "it.playback = 'playing'; it.canPause = true; it.canResume = false; it.start = null; it.title = 'Song'; it.artist = 'Somebody';"
                  " it.onStage = { songId:'queen', entryId:'x' }; it.time = { startSec:0, endSec:200, positionSec:60, playing:true, canSkipToLyrics:false }; " + code)

    def holding(self):
        page = self.page
        self.running()
        open_stage(page)
        settled(page)
        for button, action, again in (("#restart", "restart", "sofa.again_restart"), ("#skipSong", "skip-song", "sofa.again_end")):
            before = len(self.sent("control", action))
            # Let go too early
            at = place(page, button)
            mouse(page, "mousePressed", at)
            page.until("it shows that it is held", f"document.querySelector('{button}').dataset.live === 'holding'")
            page.js("Promise.all([refresh(), refreshControls()])")
            assert page.js(f"document.querySelector('{button}').dataset.live") == "holding", "a refresh lets go"
            time.sleep(0.3)
            filled = page.js(f"parseFloat(getComputedStyle(document.querySelector('{button} .fg')).strokeDashoffset)")
            assert filled < 170, "the ring closes"
            mouse(page, "mouseReleased", at)
            assert not page.js(f"document.querySelector('{button}').dataset.live")
            page.until("let go, it asks", f"document.querySelector('{button}').textContent === t('{again}')")
            assert len(self.sent("control", action)) == before
            if button == "#restart":
                self.picture("s6-hold")
            # The second tap does it; a double tap does not
            page.js("forgetArmed(); showStage()")
            press(page, button)
            press(page, button)
            time.sleep(0.1)
            assert len(self.sent("control", action)) == before, "a double tap"
            time.sleep(0.6)
            press(page, button)
            page.until("done in two steps", f"SENT.filter(one => one[1].action === '{action}').length === {before + 1}")
            # The same with the keyboard
            time.sleep(0.8)
            page.js(f"document.querySelector('{button}').focus()")
            for _ in range(2):
                for kind in ("keyDown", "keyUp"):
                    page.send("Input.dispatchKeyEvent", {"type": kind, "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, **({"text": "\r"} if kind == "keyDown" else {})})
                time.sleep(0.7)
            assert len(self.sent("control", action)) == before + 2, "with the keyboard"
            # Held to its end
            at = place(page, button)
            mouse(page, "mousePressed", at)
            page.until("held long enough", f"SENT.filter(one => one[1].action === '{action}').length === {before + 3}", 3)
            mouse(page, "mouseReleased", at)
            time.sleep(0.2)
            assert len(self.sent("control", action)) == before + 3 and page.js("armed") is None, "letting go does nothing more"
            time.sleep(0.6)

    def time_line(self):
        page = self.page
        start, end = place(page, "#seek", 0.3), place(page, "#seek", 0.75)
        before = len(self.sent("control", "seek-to"))
        mouse(page, "mousePressed", start)
        mouse(page, "mouseMoved", end)
        there = page.js("Number(el('seek').value)")
        page.js("Promise.all([refresh(), refreshControls()])")
        time.sleep(0.6)
        now = page.js("[Number(el('seek').value), held.has('seek'), el('seek').max, controls.time.positionSec]")
        assert now[0] == there and 140 < there < 160, (there, now)
        assert page.js("el('pos').textContent") == page.js(f"clock({there})"), "it says where the song will go on"
        assert len(self.sent("control", "seek-to")) == before, "only when it is let go"
        mouse(page, "mouseReleased", end)
        page.until("one request", f"SENT.filter(one => one[1].action === 'seek-to').length === {before + 1}")
        assert self.sent("control", "seek-to")[-1]["value"] == there

    def duet(self):
        """Who sings which voice, while it is sung; swapped under More, until it starts."""
        page, me = self.page, NAMES[self.lang]
        # The second voice has a microphone and no name; the third microphone was put down
        code = ("it.isDuet = true; it.voiceNames = ['Freddie', 'David']; it.players = [0, 1, 2].map(i => ({ id:i + 1, name:['Red', 'Blue', 'Green'][i],"
                " singer:[%s, null, null][i], selected:i < 2, voice:[0, 1, -2][i], mixGain:.5, mixKnob:.5 }));" % json.dumps(me))
        self.running(code)
        lines = page.js("[...document.querySelectorAll('#opened .takes [data-key^=p]')].map(one => one.textContent)")
        # An unnamed microphone is named in the phone's language, not in the TV's
        assert lines == page.js("[t('sofa.me', state.me) + ' · ' + micName(micOf(1)) + 'Freddie', micName(micOf(2)) + 'David']"), lines
        press(page, "#openMore")
        page.until("the duet's row", shown("#duetRow"))
        assert not page.js(shown("#duetSwap")), "the TV refuses it once the song counts down"
        press(page, "#moreClose")
        self.bend("controls", READY + code)
        page.js("openMore()")
        page.until("before it starts", shown("#duetSwap"))
        assert page.js("el('duetLine').textContent.includes(state.me)"), "who, not which microphone"
        press(page, "#duetSwap")
        page.until("swapped", "SENT.some(one => one[1].action === 'duet-voices')")
        assert self.sent("control", "duet-voices")[-1] == {"action": "duet-voices", "voice1PlayerIds": [2], "voice2PlayerIds": [1]}
        self.picture("s7-more-duet")
        press(page, "#moreClose")
        self.running()
        page.js("openStage()")
        settled(page)

    def whose_microphones(self):
        """The TV's own answers, only held still: a song names those who sing it, and the next one nobody of the song before."""
        page, me = self.page, NAMES[self.lang]
        page.js("closeOpened(), closeSheets(), openTab('songsView'), scrollTo(0, 0)")
        self.bend("state")
        self.bend("controls")
        for name in ("Bo", "Cy"):
            self.check.api("singers", action="add", name=name)
        first, second = json.dumps(self.duets[0][0]), json.dumps(self.singles[0][0])
        page.js(f"(async () => {{ await enqueue(charts.get({first}), [{{ name:state.me, voice:0 }}, {{ name:'Bo', voice:1 }}], false);"
                f" await enqueue(charts.get({second}), [{{ name:'Cy' }}], false); await Promise.all([refresh(), refreshControls()]); hideToast(); }})()")
        # Before it starts: which microphone is mine
        page.until("mine", "document.querySelector('#stage [data-take]') !== null")
        settled(page)
        names = "[...document.querySelectorAll('#opened .takes [data-key^=p] b')].map(one => one.textContent.split(' · '))"
        # The stand-in's song is over in seconds: what the TV says of it while it runs is kept
        hold = ("void (window.KEPT = window.AFTER = null, BEND.controls = it => { if (['countdown', 'playing'].includes(it.playback) && it.title) window.KEPT ??= { ...it, start:null, playback:'playing' }; Object.assign(it, KEPT); },"
                " BEND.state = it => { window.AFTER ??= it.afterThis; if (AFTER) Object.assign(it, { afterThis:AFTER, next:null, rating:null }); })")
        page.js(hold)
        press(page, "#startNext")
        page.until("it runs", "Promise.all([refresh(), refreshControls()]).then(() => KEPT !== null && AFTER !== null && stageKind() === 'singing')")
        page.js("openStage()")
        settled(page)
        found, mics = page.js(names), page.js("state.mics.map(micName)")
        assert [one[0] for one in found] == [page.js("t('sofa.me', state.me)"), "Bo"] and all(one[1] in mics for one in found), (found, mics)
        self.picture("s21-who-sings")
        page.js("closeOpened()")
        assert page.js("document.querySelector('#stage [data-take]') === null && state.afterThis.entryId === songToCome().entry"), "somebody else sings the next one"
        self.bend("state")
        self.bend("controls")
        page.until("it is over", "refreshControls().then(() => refresh()).then(() => stageKind() === 'rate')", 20)
        # What the TV answers now is still about the song before
        assert page.js("state.next?.takes.some(one => one.name === state.me) && state.next.entryId !== songToCome().entry"), page.js("state.next")
        # "Is Blue yours?" is about the song before too
        self.bend("state", "it.askMine = { planned:2, now:1 };")
        assert page.js("stageKind()") == "rate", "asked over the result"
        self.bend("state")
        said = "[...document.querySelectorAll('#stage :is(.you, .wn, .lack, .who, .mb), #opened .mb')].filter(one => one.checkVisibility()).map(one => one.textContent)"
        for how, where in (("null", "the stars"), ("openSound()", "one line"), ("(closeSheets(), openStage())", "opened")):
            page.js(f"void {how}")
            page.js("showStage()")
            settled(page)
            assert page.js(said) == [], (where, page.js(said))
            assert "Cy" in page.js("el('opened').checkVisibility() ? el('opened').textContent : el('stage').textContent"), where
            self.picture("s21-after-" + where.replace(" ", "-"))
        page.js("closeOpened(), closeSheets()")
        settled(page)
        page.js(hold)
        press(page, "#stage #startNext")
        page.until("it runs", "refreshControls().then(() => KEPT !== null && stageKind() === 'singing')")
        page.js("openStage()")
        assert [one[0] for one in page.js(names)] == ["Cy"], page.js(names)
        page.js("closeOpened()")
        self.bend("state")
        self.bend("controls")
        page.until("over too", "refreshControls().then(() => refresh()).then(() => stageKind() === 'rate')", 20)
        press(page, "#rateClose")
        for name in ("Bo", "Cy"):
            self.check.api("singers", action="remove", name=name)

    def sound(self):
        """A slider under a finger stays there; music and the first singer only for a song that has them apart."""
        page = self.page
        sliders = "document.querySelectorAll('#volumes input').length"
        self.running("it.hasTrackMix = false;")
        press(page, "#openSound")
        page.until("two sliders", f"{sliders} === 2")
        assert not page.js(shown("#music .mus")), "music between songs while one runs"
        self.running("it.hasTrackMix = true;")
        page.until("four", f"{sliders} === 4")
        first = "#volumes .sl:first-child input"
        mouse(page, "mousePressed", place(page, first, 0.3))
        mouse(page, "mouseMoved", place(page, first, 0.6))
        there = page.js(f"document.querySelector({json.dumps(first)}).value")
        page.js("Promise.all([refresh(), refreshControls()])")
        assert page.js(f"document.querySelector({json.dumps(first)}).value") == there, "a refresh moved it"
        mouse(page, "mouseReleased", place(page, first, 0.6))
        page.until("sent", "SENT.some(one => one[1].action === 'volume')")
        press(page, "#soundClose")

    def for_this_song(self):
        """Pause and on again, the intro, and everything under More: each asks the TV for what it says."""
        page = self.page
        sent = lambda action: self.sent("control", action)[-1]
        self.running("it.time.canSkipToLyrics = true; it.speed = 1.1; it.lyricsHiding = 2; it.isSpeedRound = false;")
        page.js("closeOpened(); scrollTo(0, 0)")
        settled(page)
        press(page, "#skipIntro")
        page.until("the intro", "SENT.some(one => one[1].action === 'skip-lyrics')")
        press(page, "#playPause")
        page.until("a pause", "SENT.some(one => one[1].action === 'pause')")
        self.running("it.playback = 'paused'; it.canPause = false; it.canResume = true;")
        stage(page, "paused")
        settled(page)
        self.picture("s12-paused")
        self.readable("paused")
        press(page, "#playPause")
        page.until("on again", "SENT.some(one => one[1].action === 'resume')")
        self.running("it.speed = 1.1; it.lyricsHiding = 2; it.isSpeedRound = false;")
        assert not page.js(shown("#skipIntro")), "only while there is one"
        open_stage(page)
        press(page, "#openMore")
        speeds = page.js("[...document.querySelectorAll('#speeds button')].map(one => [Number(one.dataset.speed), one.getAttribute('aria-pressed')])")
        assert speeds == [[0.75, "false"], [1, "false"], [1.1, "true"], [1.25, "false"], [1.5, "false"]], speeds
        press(page, "#speeds [data-speed='1.5']")
        page.until("the speed", "SENT.some(one => one[1].action === 'speed')")
        assert sent("speed")["value"] == 1.5
        for button, action in (("speedRound", "speed-round"), ("hideNotes", "hide-notes"), ("hidePoints", "hide-points"), ("keep", "keep")):
            wanted = page.js(f"el('{button}').getAttribute('aria-pressed') !== 'true'")
            press(page, "#" + button)
            page.until(action, f"SENT.some(one => one[1].action === '{action}')")
            assert sent(action)["enabled"] == wanted, action
        # What a step hides is said while the finger is still on it
        page.js("el('hiding').value = 4, el('hiding').dispatchEvent(new Event('input'))")
        page.js("Promise.all([refresh(), refreshControls()])")
        assert page.js("[el('hiding').value, el('hidingAbout').textContent === t('sofa.hide_4_about')]") == ["4", True]
        assert not self.sent("control", "lyrics-hiding"), "only when it is let go"
        page.js("el('hiding').dispatchEvent(new Event('change'))")
        page.until("hidden", "SENT.some(one => one[1].action === 'lyrics-hiding' && one[1].value === 4) && !held.has('hiding')")
        press(page, "#moreClose")

    def in_one_line(self):
        """Small, the stage still says it whole when there is no song to name; one without a title is not left blank."""
        page = self.page
        page.js("closeOpened(), closeSheets()")
        page.until("what was sung", "refreshTonight().then(() => tonight?.songs.length > 0)")
        cut = "[...document.querySelectorAll('#stage .ln .tx > *')].filter(one => one.scrollWidth > one.clientWidth).map(one => one.textContent)"
        for kind, idle in (("empty", 0), ("idle", 1800)):
            self.bend("controls", "it.playback = 'idle'; it.title = null; it.queue = []; it.onStage = null;")
            self.bend("state", f"it.idleSec = {idle}; it.canEnd = true; it.rating = null;")
            page.js("el('search').focus()")
            page.until(kind, f"stageKind() === '{kind}' && document.querySelector('#stage .ln .tx') !== null")
            assert page.js("document.querySelectorAll('#stage .ln .tx > *').length") == 2 and page.js(cut) == [], (kind, page.js(cut))
            self.picture("s14-small-" + kind)
            page.js("el('search').blur()")
        self.bend("state")
        self.running("it.title = null; it.time.canSkipToLyrics = true;")
        page.until("a name for it", "document.querySelector('#stage .ln b').textContent === t('sofa.on_the_tv') && " + shown("#skipIntro"))
        self.running()

    def with_keys(self):
        """Escape closes what lies on top, one at a time, and the focus goes back to the button that opened it."""
        page = self.page
        page.js("closeOpened(), closeSheets()")
        pick_song(page, self.singles[0])
        page.js("el('whoSings').focus(), el('whoSings').click()")
        page.until("who sings", shown("#whoSheet"))
        assert page.js("el('whoSheet').contains(document.activeElement)"), "the focus is in the sheet"
        escape = lambda: [page.send("Input.dispatchKeyEvent", {"type": kind, "key": "Escape", "code": "Escape", "windowsVirtualKeyCode": 27}) for kind in ("keyDown", "keyUp")]
        escape()
        page.until("only the upper one is closed", "!" + shown("#whoSheet") + " && " + shown("#songSheet"))
        assert page.js("document.activeElement.id") == "whoSings"
        escape()
        page.until("both", "!" + shown("#songSheet"))
        type_into(page, "#search", "")
        page.js("el('search').blur()")

    def not_added(self):
        """Nobody sings: no way into the queue. What the TV refuses is said in the open sheet, and the choice stays."""
        page, me = self.page, NAMES[self.lang]
        page.js("closeOpened()")
        pick_song(page, self.singles[0])
        open_who(page)
        for name in page.js("chosen.map(one => one.name)"):
            press(page, person(name) + " .pick")
        assert page.js("el('whoAdd').disabled"), "nobody chosen"
        press(page, person(me) + " .pick")
        press(page, "#whoClose")
        assert not page.js("el('singLater').disabled")
        for code, text in (("unknown_mic|3", "t('sofa.queue_unknown_mic', 3)"), ("singers", "t('sofa.queue_singers')"), ("later", "t('sofa.queue_later')")):
            page.js(f"void (REFUSE.queue = [409, {{ message:'{code}' }}])")
            press(page, "#singLater")
            page.until(code, f"document.querySelector('#songSheet').textContent.includes({text})")
            assert page.js(shown("#songSheet")) and page.js("chosen.map(one => one.name)") == [me], "nothing is lost"
        for refusal, text in (("[404, {}]", "sofa.queue_gone"), ("'offline'", "sofa.add_unknown")):
            page.js(f"void (REFUSE.queue = {refusal})")
            press(page, "#singLater")
            page.until(text, f"document.querySelector('#songSheet').textContent.includes(t('{text}'))")
        self.picture("s13-not-added")
        page.js("void (REFUSE.queue = null, closeSheets())")
        # The + beside a song: the same, in the message
        page.js("void (REFUSE.queue = [404, {}])")
        press(page, "#songs .song .add")
        page.until("why, and which song", "el('toastText').textContent === document.querySelector('#songs .song b').textContent + ': ' + t('sofa.queue_gone')")
        page.js("void (REFUSE.queue = null, hideToast())")
        type_into(page, "#search", "")
        page.js("el('search').blur()")

    def who_left(self):
        """Whoever leaves is out of the choice at once, with only the song's sheet open, and also when the TV knows it first."""
        page, me = self.page, NAMES[self.lang]
        added = lambda: self.sent("queue", "add")[-1]["singers"]
        for name in ("Cy", "Di", "Flo"):
            self.check.api("singers", action="add", name=name)
        page.until("they came", "refresh().then(() => ['Cy', 'Di', 'Flo'].every(name => state.singers.some(one => one.name === name)))")
        pick_song(page, self.singles[0])
        page.js("pickSingers([{ name:state.me }, { name:'Cy' }, { name:'Di' }])")
        self.check.api("singers", action="remove", name="Cy")
        page.until("out of the button", "refresh().then(() => el('whoSings').textContent === whoLabel([{ name:state.me }, { name:'Di' }]))")
        page.js("void (REFUSE.queue = [409, { message:'unknown_singer|Di' }])")
        press(page, "#singLater")
        page.until("why", "el('songError').textContent === t('sofa.queue_unknown_singer', 'Di')")
        page.js("void (REFUSE.queue = null)")
        press(page, "#singLater")
        page.until("added for who is left", "!" + shown("#songSheet"))
        assert added() == [{"name": me}], added()
        # Nobody left: no dead button, the list opens and says why
        page.js("openSong(library[0]), pickSingers([{ name:'Flo' }])")
        self.check.api("singers", action="remove", name="Flo")
        page.until("nobody", "refresh().then(() => !chosen.length)")
        for button in ("#singNext", "#singLater"):
            press(page, button)
            page.until("the list, and why", shown("#whoSheet") + " && el('whoError').textContent === t('sofa.queue_unknown_singer', 'Flo')")
            press(page, "#whoClose")
        page.js("pickSingers([])")
        press(page, "#singLater")
        page.until("nobody was chosen", shown("#whoSheet") + " && el('whoError').textContent === t('sofa.queue_singers')")
        self.picture("s16-nobody-left")
        self.check.api("singers", action="remove", name="Di")
        page.js("closeSheets()")
        type_into(page, "#search", "")
        page.js("el('search').blur()")

    def one_tap(self):
        """On a slow line a second tap, and one on the button beside it, does nothing until the answer is there."""
        page = self.page
        page.js("closeOpened(), closeSheets(), void (SLOW.queue = SLOW.control = 500)")
        songs = lambda: len(self.sent("queue", "add"))
        before = songs()
        page.js("openSong(library[0]), pickSingers([{ name:state.me }]), ['singLater', 'singLater', 'singNext', 'whoAdd'].forEach(id => el(id).click())")
        page.until("added", "!" + shown("#songSheet"))
        assert songs() == before + 1, "Add"
        # Also when the list was drawn anew meanwhile
        page.js("state.soloDefaults = [{ name:state.me }], document.querySelector('#songs .song .add').click(), forgetRows(), showSongs(false), document.querySelector('#songs .song .add').click()")
        page.until("the +", "!adding.size")
        assert songs() == before + 2, "+"
        self.bend("state", "it.rating = null; it.next = null; it.askMine = null;")
        self.bend("controls", READY)
        page.until("Start", shown("#startNext"))
        settled(page)
        page.js("void (REFUSE.control = [409, { code:'later' }])")
        before = len(self.sent("control", "play"))
        page.js("el('startNext').click(), el('startNext')?.click(), startNext(), void 0")
        page.until("answered", "!isStarting")
        assert len(self.sent("control", "play")) == before + 1, "Start"
        page.js("void (SLOW.queue = SLOW.control = 0, REFUSE.control = null)")
        self.bend("controls")
        self.bend("state")
        page.js("refreshControls().then(() => Promise.all(controls.queue.map(one => control({ action:'remove-queue', songId:one.id }))))")
        page.until("an empty queue", "!controls.queue.length")

    def undone(self):
        """Taken out and put back: before the first song that is left behind it, and the message says where."""
        page = self.page
        a, b, c, d = (json.dumps(song[0]) for song in (self.singles + self.singles)[:4])
        page.js(f"(async () => {{ for (const id of [{a}, {b}, {c}, {d}]) await enqueue(charts.get(id), [{{ name:state.me }}], false); await refreshControls(); }})()")
        page.until("four songs", "controls.queue.length === 4")
        take_out = "(async at => { const one = controls.queue[at]; await removeQueued(songOf(one.songId, one.title, one.artist, one.id)); })"
        titles = [one["title"] for one in page.js("controls.queue")]
        last = page.js("controls.queue[2].id")
        page.js(take_out + "(1)")
        page.js(f"control({{ action:'remove-queue', songId:{json.dumps(last)} }})")
        said = "el('toastText').textContent === t('%s', " + json.dumps(titles[1]) + ")"
        page.js("el('toastDo').click()")
        page.until("where it was", said % "sofa.back_in_place")
        assert page.js("controls.queue.map(one => one.title)") == [titles[0], titles[1], titles[3]]
        page.js(take_out + "(1)")
        page.js("void (REFUSE.control = [409, { code:'library.unavailable', message:'gone' }]), el('toastDo').click()")
        page.until("at the end", said % "sofa.back_at_end")
        page.js("void (REFUSE.control = null)")
        assert page.js("controls.queue.map(one => one.title)") == [titles[0], titles[3], titles[1]]
        page.js("Promise.all(controls.queue.map(one => control({ action:'remove-queue', songId:one.id }))).then(hideToast)")
        page.until("an empty queue", "!controls.queue.length")

    def whole_names(self):
        """A title and the names of a duet's parts are never cut on the song's sheet, however long."""
        page = self.page
        page.js("""(() => { const row = [...library[0]]; row[1] = 'A Very Long Title '.repeat(9).trim(); row[9] = 2; row[8] = ['The one who sings high above all of the others', 'Low'];
            openSong(row); pickSingers([{ name:state.me, voice:0 }], { duet:true, parts:row[8] }); })()""")
        cut = "[...document.querySelectorAll('%s')].filter(one => one.scrollHeight > one.clientHeight + 1 || one.scrollWidth > one.clientWidth + 1).length"
        assert page.js(cut % "#songTitle") == 0 and page.js("getComputedStyle(el('songTitle')).webkitLineClamp") == "none"
        self.picture("s17-long-title")
        page.js("openWho()")
        assert page.js(cut % "#voices .seg button") == 0 and page.js("getComputedStyle(document.querySelector('#voices .seg button')).webkitLineClamp") == "none"
        self.picture("s17-long-parts")
        page.js("closeSheets()")

    def refreshes(self):
        """What somebody types, where a list was left and what has the focus: all as before."""
        page = self.page
        page.js("closeOpened()")
        pick_song(page, self.singles[0])
        open_who(page)
        type_into(page, "#someoneName", "Zo")
        page.js("document.querySelector('#whoSheet > div').scrollTop = 40")
        before = page.js("document.querySelector('#whoSheet > div').scrollTop")
        self.check.api("singers", action="add", name="Bea")
        page.until("somebody came", "refresh().then(() => document.querySelector('#voices [data-person=Bea]') !== null)")
        assert page.js("[document.activeElement.id, el('someoneName').value, document.querySelector('#whoSheet > div').scrollTop]") == ["someoneName", "Zo", before]
        # Whoever leaves drops out of the choice by themselves
        press(page, person("Bea") + " .pick")
        self.check.api("singers", action="remove", name="Bea")
        page.until("gone", "refresh().then(() => !chosen.some(one => one.name === 'Bea'))")
        page.js("closeSheets()")
        type_into(page, "#search", "")

    def is_it_yours(self):
        """Over an opened song, over a sheet and over a sheet on a sheet; both microphones named."""
        page = self.page
        asked = "it.askMine = { planned:2, now:1 };"
        for opening in ("openStage()", "closeOpened(); openSound()", "closeSheets(); openSong(library[0]); openWho()", "closeSheets()"):
            self.bend("state")
            self.bend("controls", READY)
            page.js(f"void ({opening.replace('; ', ', ')})")
            self.bend("state", asked)
            page.until("asked", shown("#mineYes"))
            for button in ("#mineYes", "#mineNo"):
                place(page, button)
            said = page.js("el('mine').textContent")
            # With a sheet open only the question is there
            assert "Red, taped" in said and (page.js("micName(micOf(2))") in said) == (page.js("openSheets().length") == 0), said
            if "openWho" in opening:
                self.picture("s8-is-this-yours")
        # However long the name: all of it can be read, on the page, over a sheet and scrolled
        self.bend("state", asked + " it.mics.find(one => one.mic === 1).name = 'The red one with the long black cable, 2';")
        for how in ("closeSheets(), scrollTo(0, 0)", "openSound()", "closeSheets(), scrollTo(0, 400)"):
            page.js(how)
            page.until("the long name", "el('mineTitle').textContent.includes('long black cable, 2') && isSettled()")
            assert page.js("""[...document.querySelectorAll('#mine .tx > *')].every(one => one.scrollWidth <= one.clientWidth && one.scrollHeight <= one.clientHeight + 1)"""), (how, "cut")
            self.picture("s8-long-name")
        page.js("closeSheets(), scrollTo(0, 0)")
        self.bend("state", asked)
        settled(page)
        press(page, "#mineYes")
        page.until("answered", "SENT.some(one => one[0] === 'mics' && one[1].action === 'mine')")
        self.bend("state")
        page.js("hideToast()")

    def microphones(self):
        """I have none; somebody else has none."""
        page, me = self.page, NAMES[self.lang]
        take = "{ name:%s, mic:%s, voice:null, voiceName:null, keeps:false, from:null, voiceOf:null, heard:false }"
        self.bend("state", "it.next = { entryId:'x', takes:[" + take % (json.dumps(me), "null") + "] };")
        page.until("a way to one", shown("#takeOne"))
        self.says_whole()
        self.picture("s9-no-microphone")
        # Kept, passed on by somebody, from the table; the same under a running song. In a duet, whose part it is.
        mine = "{ name:%s, mic:2, voice:0, voiceName:'Freddie', keeps:%s, from:%s, voiceOf:null, heard:false }"
        for how, keeps, giver, during, after in (("keep", "true", "null", "take_keep", "after_keep"), ("from", "false", "'Bo'", "take_from", "after_from"),
                                                 ("take", "false", "null", "take_table", "after_take")):
            said = lambda key: "t('sofa." + key + "', " + ("'Bo', " if how == "from" else "") + "micName(micOf(2)))"
            self.bend("state", "it.next = { entryId:'x', takes:[" + mine % (json.dumps(me), keeps, giver) + "] };")
            page.until(how, f"document.querySelector('#stage [data-take={how}] > span:last-child')?.textContent === {said(during)}")
            self.says_whole()
            page.js("openStage()")
            page.until("my part", "document.querySelector('#opened .takes').textContent.includes('Freddie')")
            page.js("closeOpened()")
            self.bend("state", "it.afterThis = { entryId:'after', takes:[" + mine % (json.dumps(me), keeps, giver) + "] };")
            self.running("it.queue = [{ id:'after', songId:'abba', title:'Waterloo', artist:'ABBA', available:true, singers:[] }];")
            page.until(how + " after this song", f"document.querySelector('#stage [data-take={how}] > span:last-child')?.textContent === {said(after)}")
            self.says_whole()
            # Planned for a song that is not the next one any more
            self.running("it.queue = [{ id:'other', songId:'abba', title:'Waterloo', artist:'ABBA', available:true, singers:[] }];")
            assert page.js("document.querySelector('#stage [data-take]')") is None, "a plan of another song"
            self.bend("controls", READY)
        self.bend("state", "it.next = { entryId:'x', takes:[" + take % (json.dumps(me), 2) + "," + take % ('"Bo"', "null") + "] };")
        page.until("who lacks one", shown("#giveMic") + " && document.querySelector('.lack').textContent.includes('Bo')")
        self.picture("s10-somebody-without")
        self.readable("next")
        self.bend("state")

    def stars_in_one_line(self):
        """Beside Start stands the song it starts; the stars are one tap away, also with a sheet open, and say who sang it."""
        page, me = self.page, NAMES[self.lang]
        page.js("closeOpened(), closeSheets(), openTab('songsView'), scrollTo(0, 0)")
        self.bend("controls", READY)
        self.bend("state", "it.rating = { round:'line-1', songId:'abba', title:'Waterloo', artist:'ABBA', liked:null, accuracy:null }; it.next = { entryId:'x', takes:[{ name:%s, mic:null }] };" % json.dumps(me))
        page.until("the card", shown("#rateCard"))
        # The artist is back, and that I have no microphone is said here too
        no_mic = "document.querySelector('#stage .you.wn')?.textContent === t('sofa.no_mic')"
        assert page.js("document.querySelector('#rateCard .top').textContent.includes('ABBA') && " + no_mic), "the card"
        self.picture("s18-stars-no-microphone")
        page.js("openSound()")
        line = "document.querySelector('#stage .ln')"
        page.until("one line", line + " !== null")
        assert page.js(f"{line}.querySelector('b').textContent") == "Song" and page.js(shown("#startNext") + " && " + no_mic), "another song beside Start"
        settled(page)
        self.picture("s18-stars-in-one-line")
        press(page, "#rateLine")
        page.until("the stars over a sheet", shown("#rateLiked") + " && " + shown("#soundSheet"))
        self.picture("s18-stars-over-a-sheet")
        # By keyboard: the focus goes to the stars, and back to the line with them
        page.js("closeSheets(), openSound(), el('rateLine').focus()")
        page.send("Input.dispatchKeyEvent", {"type": "keyDown", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "text": "\r"})
        page.until("the focus on the stars", "document.activeElement?.closest('#rateLiked') !== null && document.activeElement !== document.body")
        press(page, "#rateLiked [data-stars='4']")
        page.until("sent", "SENT.some(one => one[0] === 'rate' && one[1].liked === 4)")
        page.js("el('songsView').style.minHeight = '3000px', hideSheet('soundSheet'), scrollTo(0, 400)")
        page.until("a line again", f"isScrolled && {line} !== null")
        settled(page)
        press(page, "#rateLine")
        page.until("where the list is", shown("#rateLiked") + " && scrollY > 300")
        page.js("document.querySelector('#rateLiked button').focus({ preventScroll:true }), scrollBy(0, 200)")
        page.until("and away with the list", f"{line} !== null && document.activeElement.id === 'rateLine'")
        page.js("el('songsView').style.minHeight = '', scrollTo(0, 0), hideToast()")
        self.bend("state")

    def only_gone(self):
        """Songs wait, but none of them can be sung: the stage does not say that the queue is empty."""
        page = self.page
        self.bend("controls", "it.playback = 'idle'; it.title = null; it.onStage = null; it.queue = [{ id:'g', songId:'gone', title:'Gone', artist:'Nobody', available:false }];")
        for idle in (0, 1800):
            self.bend("state", f"it.idleSec = {idle}; it.canEnd = true; it.rating = null;")
            for how in ("closeSheets()", "openSound()"):
                page.js(how + ", showStage()")
                said = page.js("el('stage').textContent")
                assert page.js("t('sofa.queue_only_gone')") in said and page.js("t('sofa.queue_is_empty')") not in said, (idle, how, said)
                assert page.js("[...document.querySelectorAll('#stage .wraps')].every(one => one.scrollWidth <= one.clientWidth)"), "cut"
                self.picture(f"s19-only-gone-{idle}")
        page.js("closeSheets()")

    def always_more(self):
        """With an empty queue too: speed, hiding and Keep, beside the sound; a step of hiding has its short name."""
        page = self.page
        self.bend("controls", "it.playback = 'idle'; it.title = null; it.onStage = null; it.queue = []; it.speed = 1; it.lyricsHiding = 2;")
        self.bend("state", "it.rating = null; it.askMine = null;")
        page.js("scrollTo(0, 0)")
        page.until("nothing waits", "stageKind() === 'empty'")
        settled(page)
        press(page, "#stage #openSound")
        page.until("the sound", shown("#soundSheet"))
        assert page.js("[...document.querySelectorAll('.mus .tx > *')].every(one => one.scrollWidth <= one.clientWidth)"), "cut"
        self.picture("s20-sound-and-more")
        press(page, "#soundMore")
        page.until("more", shown("#moreSheet") + " && !" + shown("#soundSheet") + " && el('moreTitle').textContent === t('sofa.more')")
        assert page.js("el('hidingStep').textContent === t('sofa.hide_2') && el('hiding').getAttribute('aria-valuetext').startsWith(t('sofa.hide_2'))"), "the step's name"
        self.picture("s20-more")
        for button, action in (("#speeds [data-speed='1.25']", "speed"), ("#keep", "keep")):
            before = len(self.sent("control", action))
            press(page, button)
            page.until(action, f"SENT.filter(one => one[1].action === '{action}').length > {before}")
        page.js("closeSheets(), hideToast()")

    def read_out(self):
        """What a screen reader needs: another track is told, the search is named in the new language, the focus comes back."""
        page = self.page
        self.bend("state", "it.backgroundEnabled = true; it.backgroundTrack = 'One'; it.rating = null;")
        page.js("openSound()")
        page.until("the track", "document.querySelector('#music .track')?.textContent === 'One'")
        page.js("void (window.TRACK = document.querySelector('#music .track'))")
        self.bend("state", "it.backgroundEnabled = true; it.backgroundTrack = 'Two'; it.rating = null;")
        page.until("the next track, told", "TRACK.isConnected && TRACK.textContent === 'Two' && TRACK.getAttribute('role') === 'status'")
        page.js("closeSheets()")
        name = "el('search').getAttribute('aria-label')"
        for lang in ("pl" if self.lang == "en" else "en", self.lang):
            page.js(f"pickLanguage('{lang}')")
            page.until(lang, f"language() === '{lang}'")
            assert page.js(name + " === t('sofa.tab_songs')"), page.js(name)
        self.bend("state")
        self.bend("controls", READY)
        for close in ("el('openedClose').click()", "dispatchEvent(new KeyboardEvent('keydown', { key:'Escape' }))"):
            page.js("scrollTo(0, 0)")
            settled(page)
            page.js("document.querySelector('#stage .open').focus(), openStage()")
            page.until("opened", "el('opened').contains(document.activeElement)")
            page.js(close)
            assert page.js("document.activeElement === document.querySelector('#stage .open')"), close

    def below_tonight(self):
        """One line on the pages that open from Tonight; only what wants an answer is large there, and X makes it small."""
        page = self.page
        page.js("closeOpened(), closeSheets()")
        small, no_mic = "el('stage').classList.contains('small')", "it.next = { entryId:'x', takes:[{ name:%s, mic:null }] };" % json.dumps(NAMES[self.lang])
        rated = "it.rating = { round:'below-%s', songId:'queen', title:'Song', artist:'Somebody', liked:null, accuracy:null };"
        for number, view in enumerate(("peopleView", "sungView", "makeView", "roomView")):
            self.bend("state", "it.rating = null; it.next = null;")
            self.bend("controls", READY)
            page.js(f"openTab('{view}'), scrollTo(0, 0)")
            page.until(view, f"{shown('#' + view)} && {small} && {shown('#startNext')}")
            # A line, and the page ends right above it
            assert page.js("el('stage').offsetHeight") <= 82, (view, page.js("el('stage').offsetHeight"))
            assert page.js("parseFloat(document.documentElement.style.getPropertyValue('--tall')) - el('dock').offsetHeight") == 0, view
            self.picture("s15-below-" + view)
            for code, button in ((no_mic, "#takeOne"), ("it.askMine = { planned:2, now:1 };", "#mineYes")):
                self.bend("state", "it.rating = null; it.next = null; " + code)
                page.until("large", f"!{small} && {shown(button)}")
                self.picture("s15-asked-" + button[1:])
                settled(page)
                press(page, "#stageAway")
                page.until("put away", small + " && !" + shown("#stageAway"))
                page.js("Promise.all([refresh(), refreshControls()])")
                assert page.js(small), "it stays put away"
                # Its answer is still there
                assert button == "#takeOne" or page.js(shown(button))
            self.bend("state", "it.next = null; " + rated % number)
            self.bend("controls", READY)
            page.until("the stars", f"!{small} && {shown('#rateLiked')}")
            settled(page)
            press(page, "#rateClose")
            page.until("a line again", small + " && " + shown("#startNext"))
        for view in ("homeView", "queueView", "songsView"):
            page.js(f"openTab('{view}'), scrollTo(0, 0)")
            page.until(view + " as before", f"!{small} && !{shown('#stageAway')}")
        self.bend("state")

    def says_whole(self):
        """Which microphone is mine is never cut short, also under a running song."""
        line = "document.querySelector('#stage .you > span:last-child')"
        assert self.page.js(f"{line}.scrollWidth <= {line}.clientWidth && getComputedStyle({line}).textOverflow === 'clip'"), self.page.js(line + ".textContent")

    def refused(self):
        """What the TV refuses is said in the phone's words, also over a sheet; a song of the blocked list can be sung anyway."""
        page = self.page
        for code, text in (("in_song", "sofa.in_song"), ("loading", "sofa.loading"), ("too_late", "sofa.too_late"), ("later", "sofa.control_later")):
            page.js(f"void (REFUSE.control = [409, {{ code:'{code}', message:'x' }}])")
            page.js("control({ action:'play' })")
            page.until(code, f"el('toastText').textContent === t('{text}')")
        page.js("void (REFUSE.control = 'offline')")
        page.js("control({ action:'play' })")
        page.until("no connection", "el('toastText').textContent === t('sofa.not_known')")
        page.js("void (REFUSE.control = [409, { code:'library.blacklisted_tip', message:'x' }], openSound())")
        page.js("control({ action:'sing-now', songId:'x', confirmBlacklisted:false })")
        page.until("the way out", MESSAGE + " && !el('toastDo').hidden")
        page.js("void (REFUSE.control = [409, { code:'loading' }])")
        self.covers_nothing()
        # It slides in
        time.sleep(0.4)
        press(page, "#toastDo")
        page.until("asked again", "SENT.some(one => one[1].action === 'sing-now' && one[1].confirmBlacklisted === true)")
        page.js("void (REFUSE.control = null, closeSheets())")

    def covers_nothing(self):
        """A message, also a long one with a button, lies over no button of what is open; what was under a finger stays there."""
        page = self.page
        lies = """(() => { const at = el('toast').getBoundingClientRect(); return [...document.querySelectorAll('.sheet:not([hidden]) button, .sheet:not([hidden]) input, #openedClose')]
            .filter(one => one.checkVisibility()).filter(one => { const r = one.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
              return x > at.left && x < at.right && y > at.top && y < at.bottom && el('toast').contains(document.elementFromPoint(x, y)); }).map(one => one.id || one.textContent); })()"""
        page.js("closeSheets()")
        # The long list of a sheet, scrolled; a short sheet; an opened song
        page.js("openSong(library[0]), openWho(), document.querySelector('#whoSheet > div').scrollTo(0, 60)")
        for opening in ("null", "(closeSheets(), openFilters())", "(closeSheets(), openStage())"):
            page.js(f"void {opening}")
            button = "document.querySelector('.sheet:not([hidden]):not([inert]) button.btn, #opened .btn')"
            before = page.js(f"hideToast(), {button}.getBoundingClientRect().top")
            page.js("toast('A long message that takes three lines on a phone of this width, as some of them do in Polish', { label:'Undo', act() {} })")
            time.sleep(0.4)
            assert page.js(lies) == [], (opening, page.js(lies))
            assert abs(page.js(f"{button}.getBoundingClientRect().top") - before) < 1.5, opening
        # The next song's sheet: the message of the last one is gone
        page.js("closeOpened(), toast('x', { label:'Undo', act() {} }), openSong(library[1])")
        place(page, "#singLater")
        page.until("the message gone from the next song's buttons", f"!{MESSAGE}", 1)
        page.js("closeSheets(), toast(t('library.blacklisted_tip'), { label:t('sofa.anyway'), act:() => singNow('x', true) })")

    def idle(self):
        page = self.page
        self.bend("controls", "it.playback = 'idle'; it.title = null; it.queue = []; it.onStage = null;")
        self.bend("state", "it.idleSec = 1799; it.canEnd = true; it.rating = null;")
        assert page.js("stageKind()") == "empty"
        self.bend("state", "it.idleSec = 1800; it.canEnd = true; it.rating = null;")
        page.until("half an hour", "stageKind() === 'idle' && " + shown("#endFromStage"))
        settled(page)
        self.picture("s11-idle")
        press(page, "#endFromStage")
        page.until("asked first", shown("#eveningSheet"))
        page.js("closeSheets()")
        self.bend("state")
        self.bend("controls")

    def readable(self, kind):
        """Every text of the stage with a white cover behind it: 4.5 to 1."""
        page = self.page
        page.js("""(async () => { const white = document.createElement('canvas'); white.width = white.height = 8;
            const draw = white.getContext('2d'); draw.fillStyle = '#fff'; draw.fillRect(0, 0, 8, 8);
            const image = new Image(); image.src = white.toDataURL(); await image.decode();
            document.querySelector('#stage .back .cv').replaceChildren(image); el('stage').style.setProperty('--t', '#fff'); })()""")
        texts = page.js(TEXTS % "'#stage'")
        # Pictures and text away, the ground stays; at once, so that no refresh comes between
        page.js("void document.head.append(Object.assign(document.createElement('style'), { id:'noText', textContent:'#stage * { color:transparent !important; } #stage .i, #stage .mb { visibility:hidden; }' }))")
        picture = page.send("Page.captureScreenshot", {"format": "png"})["data"]
        page.js("el('noText').remove()")
        found = page.js(CONTRAST % (json.dumps(texts), json.dumps(picture)))
        assert len(found) > 3 and all(ratio >= 4.5 for _, ratio in found), (kind, found)
        print(f"{self.lang}: {kind} on white: at least {min(ratio for _, ratio in found)}", flush=True)
        page.js("showStage()")

    def covers(self):
        """Three at a time, and only those near the screen."""
        page = self.page
        self.bend("library", "const some = it.songs; it.songs = Array.from({ length:600 }, (_, i) => { const row = [...some[i % some.length]];"
                  " row[0] = 'c' + i; row[1] = 'Song ' + i; row[10] = 'tag' + i; return row; });")
        page.js("""void (window.coversMost = 0, window.coversAsked = new Set(), setInterval(() => { coversMost = Math.max(coversMost, comingCovers.size);
            for (const one of comingCovers.values()) coversAsked.add(one.src); }, 2))""")
        page.js("(async () => { loadingLibrary = false; await loadLibrary(-1); })()")
        page.until("many songs", "library.length === 600 && document.querySelectorAll('#songs .song').length === 100")
        time.sleep(1.5)
        asked = page.js("coversAsked.size")
        assert 0 < asked < 60 and page.js("coversMost") <= 3, (asked, page.js("coversMost"))
        page.js("scrollTo(0, 100000)")
        page.until("the list goes on by itself", "document.querySelectorAll('#songs .song').length > 100")
        assert page.js("coversMost") <= 3
        self.bend("library")

    def remembered(self):
        """A tab of the old page is not there any more: the songs."""
        page = self.page
        page.js("sessionStorage.setItem('sofa_tab', 'controlsView')")
        page.go(self.check.base + "/")
        page.until("the songs", shown("#songsView") + " && " + shown("#songs .song"))
        errors = page.js("ERRORS")
        assert not errors, errors

    def blocked(self):
        """Nothing can be kept: everything works while the page is open."""
        page = self.page
        script = page.send("Page.addScriptToEvaluateOnNewDocument", {"source": BLOCKED})["identifier"]
        page.go(self.check.base + "/")
        page.until("the join view", shown("#joinView"))
        page.js("pickLanguage('pl')")
        assert page.js("document.documentElement.lang") == "pl"
        type_into(page, "#joinName", "Iga")
        press(page, "#joinSend")
        page.until("the songs", shown("#songs .song"))
        press(page, "nav.tabs button[data-tab=queueView]")
        pick_song_after_tab = shown("#queueView")
        page.until("another page", pick_song_after_tab)
        press(page, "nav.tabs button[data-tab=songsView]")
        pick_song(page, self.singles[0])
        press(page, "#singLater")
        page.until("added", "!" + shown("#songSheet"))
        self.bend("state", "it.rating = { round:'r1', songId:'abba', title:'Waterloo', artist:'ABBA', liked:null, accuracy:null };")
        type_into(page, "#search", "")
        page.js("el('search').blur(); scrollTo(0, 0)")
        page.until("a song to rate", shown("#rateClose"))
        settled(page)
        press(page, "#rateClose")
        page.until("closed while the page is open", "refresh().then(() => stageKind() !== 'rate')")
        assert not page.js("ERRORS"), page.js("ERRORS")
        page.send("Page.removeScriptToEvaluateOnNewDocument", {"identifier": script})
        self.check.api("singers", action="remove", name="Iga")

    def wider(self):
        """The same on a larger phone: what must never be cut or out of reach."""
        self.screen(412, 915)
        for part in (self.whole_names, self.is_it_yours, self.stars_in_one_line, self.only_gone, self.always_more, self.below_tonight):
            part()
        self.screen(WIDTH, HEIGHT)

    def run(self):
        self.screen(WIDTH, HEIGHT)
        self.open()
        for part in (self.flow, self.sung_tonight, self.rating, self.holding, self.time_line, self.duet, self.sound, self.for_this_song, self.in_one_line, self.with_keys, self.not_added, self.who_left, self.one_tap, self.undone, self.whole_names, self.refreshes, self.is_it_yours,
                     self.microphones, self.whose_microphones, self.stars_in_one_line, self.only_gone, self.always_more, self.read_out, self.below_tonight, self.wider, self.refused, self.idle, self.covers, self.remembered, self.blocked):
            part()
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
            page.send("Page.addScriptToEvaluateOnNewDocument", {"source": BENT})
            Stage(page, Check(args), lang, args.pictures).run()
        except Exception:
            page.picture(os.path.join(args.pictures, f"failed-stage-{lang}.png"))
            print("errors in the page:", page.js("window.ERRORS"), file=sys.stderr)
            raise
        finally:
            page.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
