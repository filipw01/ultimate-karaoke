#!/usr/bin/env python3
"""The sofa page in a real browser, on a phone's narrow screen, in both languages.

    sofa_check.py <address of a songbook, e.g. http://127.0.0.1:5055> <folder for the pictures>

Drives headless Chromium over its DevTools pipe (no other program, no Python package): joins with a name, adds
somebody without a phone, is refused a name that is taken, and checks that nothing is wider than the screen. Pictures
of each step go to the folder. Exit code 0: all went as expected; 2: no browser here (the check did not run).

The browser: $SOFA_BROWSER, else Playwright's headless shell in ~/.cache/ms-playwright.
"""

import sys
sys.dont_write_bytecode = True
from phone_check import Check, Later, arguments

import base64
import glob
import json
import os
import subprocess
import tempfile
import time

WIDTH, HEIGHT = 360, 740
# Each language joins with its own names: they are all on one evening.
RUNS = [
    ("en", {"me": "Ania", "other": "Tomek", "me_label": "Ania (me)", "no_phone": "no phone", "taken": "already called",
            "songs": "Songs", "voice2": "Voice 2", "voice": "Kasia", "free": "on the table", "nameless": "without a name", "heard": "Ewa",
            "ask": "in your hand", "answer": "not_mine",
            "voice1": "Voice 1", "move_up": "Move up", "sing_now": "Sing it now", "me_again": "Ewa (me)", "all_hidden": "Every word"}),
    ("pl", {"me": "Ola", "other": "Zosia", "me_label": "Ola (ja)", "no_phone": "bez telefonu", "taken": "ma na imię",
            "songs": "Piosenki", "voice2": "Głos 2", "voice": "Kuba", "free": "na stole", "nameless": "bez imienia", "heard": "Iga",
            "ask": "w ręce", "answer": "mine",
            "voice1": "Głos 1", "move_up": "Wyżej", "sing_now": "Śpiewamy teraz", "me_again": "Iga (ja)", "all_hidden": "Wszystkie słowa"}),
]


def pick_song(page, song):
    type_into(page, "#search", song[1])
    index = page.js("SongSearch.find(library, document.querySelector('#search').value, 'all')"
                    + f".findIndex(row => row[0] === {json.dumps(song[0])})")
    assert index >= 0, song
    while page.js("document.querySelectorAll('#songs .song').length") <= index:
        tap(page, "#moreSongs")
    tap(page, f"#songs .song:nth-child({index + 1})")


def browser():
    found = os.environ.get("SOFA_BROWSER")
    if found:
        return found
    pattern = os.path.expanduser("~/.cache/ms-playwright/chromium_headless_shell-*/chrome-linux/headless_shell")
    found = sorted(glob.glob(pattern))
    return found[-1] if found else None


class Browser:
    """One browser over --remote-debugging-pipe: JSON messages ending in a zero byte, fd 3 in, fd 4 out."""

    def __init__(self, program, profile):
        to_browser_r, self.to_browser = os.pipe()
        self.from_browser, from_browser_w = os.pipe()
        os.set_inheritable(to_browser_r, True)
        os.set_inheritable(from_browser_w, True)

        def fds():
            os.dup2(to_browser_r, 3)
            os.dup2(from_browser_w, 4)

        args = [program, "--remote-debugging-pipe", "--no-first-run", "--no-default-browser-check", "--mute-audio",
                "--disable-gpu", f"--user-data-dir={profile}", "about:blank"]
        # Not pass_fds: the fds it keeps are closed after preexec_fn has put the pipes on 3 and 4.
        self.process = subprocess.Popen(args, preexec_fn=fds, close_fds=False,
                                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(to_browser_r)
        os.close(from_browser_w)
        self.buffer = b""
        self.next_id = 0
        self.events = []
        self.session = None

    def send(self, method, params=None, session=True):
        self.next_id += 1
        message = {"id": self.next_id, "method": method, "params": params or {}}
        if session and self.session:
            message["sessionId"] = self.session
        os.write(self.to_browser, json.dumps(message).encode() + b"\0")
        while True:
            answer = self.receive()
            if answer.get("id") == self.next_id:
                if "error" in answer:
                    raise RuntimeError(f"{method}: {answer['error']}")
                return answer.get("result", {})
            self.events.append(answer)

    def receive(self):
        while b"\0" not in self.buffer:
            chunk = os.read(self.from_browser, 1 << 16)
            if not chunk:
                raise RuntimeError("the browser went away")
            self.buffer += chunk
        message, self.buffer = self.buffer.split(b"\0", 1)
        return json.loads(message)

    def open_page(self):
        page = next(t for t in self.send("Target.getTargets", session=False)["targetInfos"] if t["type"] == "page")
        self.session = self.send("Target.attachToTarget", {"targetId": page["targetId"], "flatten": True}, session=False)["sessionId"]
        self.send("Emulation.setDeviceMetricsOverride", {"width": WIDTH, "height": HEIGHT, "deviceScaleFactor": 2, "mobile": True})
        self.send("Emulation.setTouchEmulationEnabled", {"enabled": True})
        self.send("Page.enable")

    def go(self, url):
        self.send("Page.navigate", {"url": url})
        self.until("the page has loaded", "document.readyState === 'complete'")

    def js(self, expression):
        answer = self.send("Runtime.evaluate", {"expression": expression, "awaitPromise": True, "returnByValue": True})
        if "exceptionDetails" in answer:
            raise RuntimeError(f"{expression}: {answer['exceptionDetails']}")
        return answer["result"].get("value")

    feature = None

    def until(self, what, expression, seconds=10):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            ready = self.js(expression)
            if self.feature:
                problem = self.js(f"el('{self.feature}Error').textContent")
                if problem:
                    if problem == self.js(f"t('sofa.{self.feature}_later')"):
                        raise Later(self.feature)
                    raise AssertionError(f"{what}: {problem}")
            if ready:
                return
            time.sleep(0.1)
        raise AssertionError(f"waited in vain until {what}")

    def picture(self, path):
        data = self.send("Page.captureScreenshot", {"format": "png"})["data"]
        with open(path, "wb") as file:
            file.write(base64.b64decode(data))

    def close(self):
        self.process.kill()
        self.process.wait()


def shown(selector):
    return f"(() => {{ const el = document.querySelector({json.dumps(selector)}); return !!el && el.checkVisibility(); }})()"


def text(selector):
    return f"document.querySelector({json.dumps(selector)}).textContent"


def type_into(page, selector, value):
    page.js(f"(() => {{ const el = document.querySelector({json.dumps(selector)}); el.focus(); el.value = {json.dumps(value)};"
            " el.dispatchEvent(new Event('input')); })()")


def tap(page, selector):
    page.js(f"document.querySelector({json.dumps(selector)}).click()")


def fits(page, step):
    wide = page.js("Math.max(document.documentElement.scrollWidth, document.body.scrollWidth)")
    assert wide <= WIDTH, f"{step}: {wide} px wide on a {WIDTH} px screen"


def run(page, check, lang, words, pictures):
    base = check.base
    page.go(base + "/sofa")
    page.js(f"localStorage.clear(); sessionStorage.clear(); localStorage.setItem('sofa_lang', '{lang}')")
    page.go(base + "/sofa")
    page.until("the join view", shown("#joinView") + f" && document.documentElement.lang === '{lang}'")
    fits(page, "join")
    page.picture(os.path.join(pictures, f"1-join-{lang}.png"))

    type_into(page, "#joinName", "  " + words["me"] + " ")
    tap(page, "#joinSend")
    page.until("the songs, the home screen", shown("#songsView"))
    tap(page, "nav.tabs button[data-tab=homeView]")
    page.until("the singers", shown("#homeView") + f" && {text('#singers')}.includes({json.dumps(words['me_label'])})")

    tap(page, "button.add")
    page.until("the sheet", shown("#sheet"))
    type_into(page, "#sheetName", words["other"])
    tap(page, "#sheetSave")
    page.until(f"{words['other']} without a phone",
               f"!{shown('#sheet')} && {text('#singers')}.includes({json.dumps(words['other'])})"
               f" && {text('#singers')}.includes({json.dumps(words['no_phone'])})")
    fits(page, "singers")
    page.picture(os.path.join(pictures, f"2-singers-{lang}.png"))

    tap(page, "button.add")
    type_into(page, "#sheetName", words["me"].upper())
    tap(page, "#sheetSave")
    page.until("the name is refused", f"{text('#sheetError')}.includes({json.dumps(words['taken'])})")
    fits(page, "refused")
    page.picture(os.path.join(pictures, f"3-taken-{lang}.png"))
    tap(page, "#sheet .row .btn:last-child")

    # Songs: search, then "I'll sing this" for me, next.
    tap(page, "nav.tabs button[data-tab=songsView]")
    page.until("the songs", shown("#songsView") + f" && {text('nav.tabs')}.includes({json.dumps(words['songs'])})"
               " && document.querySelectorAll('#songs .song').length > 0")
    fits(page, "songs")
    page.picture(os.path.join(pictures, f"4-songs-{lang}.png"))
    if check.strict:
        assert page.js("document.querySelectorAll('#songs .song').length") == 4
    try:
        page.feature = "room"
        room(page, pictures, lang)
    except Later:
        check.skip("Room")
    finally:
        page.feature = None
    tap(page, "nav.tabs button[data-tab=songsView]")
    try:
        page.feature = "make"
        make_song(page)
    except Later:
        check.skip("making a song")
    finally:
        page.feature = None
    tap(page, "#makeSheet > div > button:last-child")
    singles, duets = check.songs()
    pick_song(page, singles[0])
    page.until("who sings", shown("#songSheet") + " && document.querySelector('#voices .chips button.on') !== null")
    for value in ("Hard", ""):
        page.js(f"""var levelBox = document.querySelector(".level"); levelBox.value = "{value}"; levelBox.dispatchEvent(new Event("change"))""")
        page.until("level saved", f"(state.singers.find(person => person.name === state.me).difficulty || '') === {json.dumps(value)} && !document.querySelector('.level').disabled")
    before = check.queue()
    tap(page, "#singNext")
    page.until("the song added", f"!{shown('#songSheet')}")
    solo = check.added(before, singles[0])

    # A duet: me in voice 1, the one without a phone in voice 2.
    before = check.queue()
    pick_song(page, duets[0])
    page.until("two voices", f"{text('#voices')}.includes({json.dumps(words['voice2'])})")
    page.js("[...document.querySelectorAll('#voices .chips')][1].querySelectorAll('button')"
            f".forEach(b => {{ if (b.textContent === {json.dumps(words['other'])}) b.click(); }})")
    page.until(f"{words['other']} in voice 2",
               "[...document.querySelectorAll('#voices .chips')][1].querySelectorAll('button.on').length === 1")
    fits(page, "who sings")
    page.picture(os.path.join(pictures, f"5-who-sings-{lang}.png"))
    tap(page, "#singLater")
    page.until("the duet added", f"!{shown('#songSheet')}")
    duet = check.added(before, duets[0])
    slots = [m["mic"] for m in check.api("state")["mics"] if m["usable"]]
    if len(slots) >= 3:
        microphones(page, words, pictures, lang, check, slots)
    else:
        check.skip("microphone actions and voice", "need three active microphones")
    queue_and_controls(page, words, pictures, lang, check, solo, duet, singles, duets, slots)
    scores(page, words, pictures, lang, check)


def room(page, pictures, lang):
    tap(page, "#roomOpen")
    page.until("Room reply", "!roomBusy")
    page.until("all settings pages", "document.querySelectorAll('#roomBody [data-page]').length === 11")
    fits(page, "room")
    page.picture(os.path.join(pictures, f"13-room-{lang}.png"))
    tap(page, "[data-page=microphones]")
    tap(page, "#roomBody summary")
    page.until("microphone setup", shown("[data-setting='1.room_color'] select"))
    fits(page, "microphone setup")
    page.js("""var markPick = document.querySelector("[data-setting='1.room_mark'] select");
               markPick.value = "ring"; markPick.dispatchEvent(new Event("change"))""")
    page.until("mark saved", """!roomBusy && document.querySelector("[data-setting='1.room_mark'] select").value === 'ring'""")
    tap(page, "#roomBody > button")
    page.until("sound settings", "document.querySelector('[data-page=sound]') !== null")
    tap(page, "[data-page=sound]")
    fits(page, "sound")
    initial = page.js("Number(document.querySelector('#roomBody input[type=range]').value)")
    tap(page, "#roomBody .step:last-child")
    page.until("one step higher", f"!roomBusy && document.querySelector('#roomBody input[type=range]').value === '{initial+1}'")
    tap(page, "#roomBody .step:first-child")
    page.until("one step lower", f"!roomBusy && document.querySelector('#roomBody input[type=range]').value === '{initial}'")
    tap(page, "#roomBody > button")
    page.until("back to room", "document.querySelector('[data-page=game]') !== null")
    tap(page, "[data-page=game]")
    was_on = page.js("document.querySelector('#roomBody .card button').getAttribute('aria-pressed') === 'true'")
    tap(page, "#roomBody .card button")
    page.until("toggle saved", "document.querySelector('#roomBody .card button').getAttribute('aria-pressed') === '" + ("true" if not was_on else "false") + "'")


def make_song(page):
    tap(page, "#makeLink")
    type_into(page, "#makeQuery", "Home Song")
    tap(page, "#makeFind")
    page.until("search reply", "!makingRequest", seconds=30)
    page.until("video found", shown("#makeOptions"))
    tap(page, "#makeOptions .chips button:last-child")
    type_into(page, "#makeWords", "A test line")
    fits(page, "make a song")
    tap(page, "#makeStart")
    page.until("making", shown("#makeStop") + " && document.querySelectorAll('#makeProgress .mr').length === 5")
    fits(page, "making")
    tap(page, "#makeStop")
    page.until("stopped", "!"+shown("#makeStop")+" && document.querySelector('#makeProgress').textContent.includes(t('sofa.make_stopped'))")


def scores(page, words, pictures, lang, check):
    """Tonight's scores; one of my songs again."""
    tap(page, "nav.tabs button[data-tab=homeView]")
    if not check.strict:
        page.js("refreshTonight()")
        fits(page, "tonight")
        page.picture(os.path.join(pictures, f"12-tonight-{lang}.png"))
        if not page.js("document.querySelector('#mySongs .x') !== null"):
            check.skip("sing again", "no matching scored song after skipping")
            return
        tap(page, "#mySongs .x")
        page.until("the song again", shown("#songSheet"))
        page.js("closeSong()")
        return
    page.until("the scores", shown("#homeView") + " && document.querySelectorAll('#scores .it').length === 4"
               " && document.querySelector('#scores .it.me') !== null"
               f" && {text('#scores .it.me')}.includes({json.dumps(words['heard'])})"
               " && document.querySelector('#scores .mb.striped') !== null"
               " && document.querySelectorAll('#mySongs .it').length === 2")
    fits(page, "tonight")
    page.picture(os.path.join(pictures, f"12-tonight-{lang}.png"))
    page.js("[...document.querySelectorAll('#mySongs .it')].find(row => row.querySelector('.x')).querySelector('.x').click()")
    page.until("the song again", shown("#songSheet") + f" && {text('#songSheet')}.includes({json.dumps(words['me_again'])})")
    tap(page, "#songSheet")
    page.js("closeSong()")


def unnamed_voice(page, check, singles, pictures, lang):
    tap(page, "nav.tabs button[data-tab=songsView]")
    pick_song(page, singles[1])
    mark = ".striped" if check.strict else ""
    target = "#voices .chips button .mb" + mark
    page.until("a voice with its badge", shown("#songSheet") + " && " + shown(target))
    page.js(f"document.querySelector({json.dumps(target)}).parentElement.click()")
    page.until("the voice chosen", shown("#voices .chips button.on .mb" + mark))
    fits(page, "who sings, a voice")
    page.picture(os.path.join(pictures, f"5b-who-sings-a-voice-{lang}.png"))
    tap(page, "#singLater")
    page.until("unnamed voice added", f"!{shown('#songSheet')}")


def queue_and_controls(page, words, pictures, lang, check, solo, duet, singles, duets, slots):
    with_voice = len(slots) >= 3 and len(singles) > 1
    if with_voice:
        unnamed_voice(page, check, singles, pictures, lang)
    elif len(slots) >= 3:
        check.skip("unnamed voice", "need another solo")
    tap(page, "nav.tabs button[data-tab=queueView]")
    page.until("the queue", shown("#queueView") + f" && document.querySelectorAll('#queued .song').length >= {3 if with_voice else 2}"
               + f" && {text('#queued')}.includes({json.dumps(words['voice1'])})")
    if with_voice:
        page.until("unnamed badge", shown("#queued .who .mb" + (".striped" if check.strict else "")))
    fits(page, "queue")
    page.picture(os.path.join(pictures, f"9-queue-{lang}.png"))
    before = [entry["id"] for entry in check.queue()]
    tap(page, "#queued .song:nth-child(2)")
    page.until("the song's sheet", shown("#queueSheet"))
    page.js(f"[...document.querySelectorAll('#queueSheet button')].find(b => b.textContent === {json.dumps(words['move_up'])}).click()")
    # An older server may reuse a queue id when the same song appears twice.
    expected = [before[1], before[0]] + before[2:] if len(set(before)) == len(before) else None
    order = "[...document.querySelectorAll('#queued .song')].map(row => row.dataset.id).join()"
    page.until("the song moved up", f"!{shown('#queueSheet')} && " + (f"{order} === {json.dumps(','.join(expected))}"
               if expected else f"{order} !== {json.dumps(','.join(before))}"))
    seen = set()
    for entry in (solo, duet):
        tap(page, "nav.tabs button[data-tab=queueView]")
        page.until("the queue again", shown("#queueView"))
        page.js("[...document.querySelectorAll('#queued .song')].find(row => row.dataset.id === "
                + json.dumps(entry["id"]) + ").click()")
        page.until("the song's sheet", shown("#queueSheet"))
        page.js(f"[...document.querySelectorAll('#queueSheet button')].find(b => b.textContent === {json.dumps(words['sing_now'])}).click()")
        loaded = check.loaded(entry)
        tap(page, "nav.tabs button[data-tab=controlsView]")
        if not check.strict:
            check.start()
        page.js("refreshControls()")
        sound(page, loaded, seen, pictures, lang)
        if entry is duet:
            game(page, words, pictures, lang)
        if not check.strict:
            check.stop()

    # Vocal parts and separate audio tracks are independent. Probe other local tracks if necessary.
    if not check.strict and len(seen) < 2:
        for row in singles[1:] + duets[1:]:
            check.api("control", action="load", songId=row[0])
            loaded = check.loaded({"title": row[1], "artist": row[2]})
            if loaded["hasTrackMix"] not in seen:
                check.start()
                page.js("refreshControls()")
                sound(page, loaded, seen, pictures, lang)
                check.stop()
                break
    if len(seen) != 2:
        check.skip("volume layout", "no separate stems" if True not in seen else "no single-track song")


def sound(page, loaded, seen, pictures, lang):
    separate = loaded["hasTrackMix"]
    seen.add(separate)
    sliders = 4 if separate else 2
    tracks = "two-tracks" if separate else "one-track"
    title = loaded["title"]
    page.until(f"the sound of {title}", shown("#soundPart") + " && " + shown("#seek")
               + f" && document.querySelectorAll('#volumes input[type=range]').length === {sliders}"
               + f" && {text('#ctlTitle')}.startsWith({json.dumps(title)})")
    fits(page, "sound")
    page.picture(os.path.join(pictures, f"10-sound-{tracks}-{lang}.png"))


def game(page, words, pictures, lang):
    tap(page, "#parts button[data-part=gamePart]")
    page.until("the game", shown("#gamePart"))
    page.js("[...document.querySelectorAll('#speeds button')].find(b => b.textContent.startsWith('1') && b.textContent.includes('25')).click()")
    page.until("speed 1.25", "document.querySelector('#speeds button.on').textContent.includes('25')")
    page.js("(() => { const el = document.querySelector('#hiding'); el.value = 5;"
            " el.dispatchEvent(new Event('input')); el.dispatchEvent(new Event('change')); })()")
    page.until("every word hidden", "document.querySelector('#hiding').value === '5'"
               f" && {text('#hidingAbout')}.includes({json.dumps(words['all_hidden'])})"
               " && fetch('/api/controls').then(r => r.json()).then(c => c.lyricsHiding === 5)")
    if page.js("el('hideNotes').getAttribute('aria-pressed') === 'true'"):
        tap(page, "#hideNotes")
        page.until("show notes first", "el('hideNotes').getAttribute('aria-pressed') === 'false'")
    tap(page, "#hideNotes")
    page.until("the notes hidden", "document.querySelector('#hideNotes').getAttribute('aria-pressed') === 'true'")
    fits(page, "game")
    page.picture(os.path.join(pictures, f"11-game-{lang}.png"))
    tap(page, "#hideNotes")
    page.until("the notes back", "document.querySelector('#hideNotes').getAttribute('aria-pressed') === 'false'")
    tap(page, "#parts button[data-part=soundPart]")


def mic_row(mic):
    return f"[...document.querySelectorAll('#mics .mr')][{mic - 1}]"


def microphones(page, words, pictures, lang, check, slots):
    """Take a free microphone, name the voice in another, pass mine on, and answer "Is this yours?"."""
    me, other = words["me"], words["other"]
    first, second, third = slots[:3]
    for mic, to in [(third, third), (second, first), (first, first)]:
        check.api("mics", action="pass", mic=mic, to={"mic": to})
    page.js("refresh()")
    tap(page, "nav.tabs button[data-tab=homeView]")
    page.until("a free microphone and a voice", f"{mic_row(second)}.textContent.includes({json.dumps(words['free'])})"
               f" && {mic_row(third)}.textContent.includes({json.dumps(words['nameless'])})")
    tap(page, f'#mics button[data-mic="{second}"]')
    page.until(f"I hold microphone {second}", f"{mic_row(second)}.textContent.includes({json.dumps(words['me_label'])})")
    fits(page, "microphones")
    page.picture(os.path.join(pictures, f"6-mics-{lang}.png"))
    tap(page, f'#mics button[data-mic="{third}"]')
    page.until("who is that", shown("#micSheet") + " && " + shown("#micName"))
    type_into(page, "#micName", words["voice"])
    fits(page, "name a voice")
    page.picture(os.path.join(pictures, f"7-name-a-voice-{lang}.png"))
    tap(page, "#micSave")
    page.until("the voice has a name", f"!{shown('#micSheet')} && {mic_row(third)}.textContent.includes({json.dumps(words['voice'])})"
               f" && {text('#singers')}.includes({json.dumps(words['voice'])})")
    tap(page, f'#mics button[data-mic="{second}"]')
    page.until("pass to", shown("#micSheet") + " && !" + shown("#micName"))
    page.js(f"[...document.querySelectorAll('#micPeople button')].find(b => b.textContent === {json.dumps(other)}).click()")
    page.until(f"{other} holds microphone {second}", f"!{shown('#micSheet')} && {mic_row(second)}.textContent.includes({json.dumps(other)})")
    # The strict fixture listens after a rename. A live run must supply its own voice.
    page.js(f"[...document.querySelectorAll('#singers .it')].find(b => b.textContent.startsWith({json.dumps(me)})).click()")
    page.until("my name", shown("#sheet"))
    type_into(page, "#sheetName", words["heard"])
    tap(page, "#sheetSave")
    page.until("name changed", "state.me === " + json.dumps(words["heard"]))
    if not check.strict:
        if not check.voice_command:
            check.skip("Is this yours?", "no SOFA_VOICE_COMMAND")
            return
        plan = check.api("state")["next"]
        if not plan or len(plan["takes"]) != 1 or plan["takes"][0]["name"] != words["heard"]:
            check.skip("Is this yours?", "no solo plan for this phone")
            return
        check.voice(next(slot for slot in slots if slot != plan["takes"][0]["mic"]))
    page.until("is this yours", shown("#mine") + f" && {text('#mineTitle')}.includes({json.dumps(words['ask'])})", seconds=15)
    fits(page, "is this yours")
    page.picture(os.path.join(pictures, f"8-is-this-yours-{lang}.png"))
    tap(page, "#mine .btn" + (".g" if words["answer"] == "not_mine" else ":not(.g)"))
    page.until("answered", f"!{shown('#mine')}")
    asked = page.js(f"fetch('/api/state?client=' + localStorage.getItem('sofa_client')).then(r => r.json()).then(s => s.askMine)")
    assert asked is None, asked


def main():
    args = arguments(pictures=True)
    check, pictures = Check(args), args.pictures
    program = browser()
    if not program:
        print("no headless browser here: set SOFA_BROWSER", file=sys.stderr)
        return 2
    os.makedirs(pictures, exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        page = Browser(program, profile)
        try:
            page.open_page()
            for lang, words in RUNS:
                run(page, check, lang, words, pictures)
                print(f"{lang}: phone checks completed")
        finally:
            page.close()
            check.report()
    return 0


if __name__ == "__main__":
    sys.exit(main())
