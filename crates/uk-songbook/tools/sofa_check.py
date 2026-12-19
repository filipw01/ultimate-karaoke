#!/usr/bin/env python3
"""The sofa page in a real browser, on a phone's narrow screen, in both languages.

    sofa_check.py <address of a songbook, e.g. http://127.0.0.1:5055> <folder for the pictures>

Drives headless Chromium over its DevTools pipe (no other program, no Python package): joins with a name, adds
somebody without a phone, is refused a name that is taken, and checks that nothing is wider than the screen. Pictures
of each step go to the folder. Exit code 0: all went as expected; 2: no browser here (the check did not run).

The browser: $SOFA_BROWSER, else Playwright's headless shell in ~/.cache/ms-playwright.
"""

import base64
import glob
import json
import os
import subprocess
import sys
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


def queue(page):
    """The queue as the TV has it: song ids."""
    return page.js("fetch('/api/state').then(r => r.json()).then(s => s.queue.map(q => q.id))")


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

    def until(self, what, expression, seconds=10):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if self.js(expression):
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


def run(page, base, lang, words, pictures):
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
               " && document.querySelectorAll('#songs .song').length === 4")
    fits(page, "songs")
    page.picture(os.path.join(pictures, f"4-songs-{lang}.png"))
    tap(page, "#roomOpen")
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
    tap(page, "#roomBody .step:last-child")
    page.until("one step higher", "document.querySelector('#roomBody input').value === '25'")
    tap(page, "#roomBody .step:first-child")
    page.until("one step lower", "document.querySelector('#roomBody input').value === '24'")
    tap(page, "#roomBody > button")
    page.until("back to room", "document.querySelector('[data-page=game]') !== null")
    tap(page, "[data-page=game]")
    tap(page, "#roomBody .card button")
    page.until("toggle saved", "document.querySelector('#roomBody .card button').getAttribute('aria-pressed') === '" + ("true" if lang == "en" else "false") + "'")
    tap(page, "nav.tabs button[data-tab=songsView]")
    tap(page, "#makeLink")
    type_into(page, "#makeQuery", "Home Song")
    tap(page, "#makeFind")
    page.until("video found", shown("#makeOptions"))
    tap(page, "#makeOptions .chips button:last-child")
    type_into(page, "#makeWords", "A test line")
    fits(page, "make a song")
    tap(page, "#makeStart")
    page.until("making", shown("#makeStop") + " && document.querySelectorAll('#makeProgress .mr').length === 5")
    fits(page, "making")
    tap(page, "#makeStop")
    page.until("stopped", "!"+shown("#makeStop")+" && document.querySelector('#makeProgress').textContent.includes(t('sofa.make_stopped'))")
    tap(page, "#makeSheet > div > button:last-child")
    type_into(page, "#search", "quen")
    page.until("Queen found", "document.querySelectorAll('#songs .song').length === 1")
    tap(page, "#songs .song")
    page.until("who sings", shown("#songSheet") + " && document.querySelector('#voices .chips button.on') !== null")
    for value in ("Hard", ""):
        page.js(f"""var levelBox = document.querySelector(".level"); levelBox.value = "{value}"; levelBox.dispatchEvent(new Event("change"))""".replace("const levelBox", "var levelBox"))
        page.until("level saved", f"(state.singers.find(person => person.name === state.me).difficulty || '') === {json.dumps(value)} && !document.querySelector('.level').disabled")
    before = len(queue(page))
    tap(page, "#singNext")
    page.until("the song added", f"!{shown('#songSheet')}")
    added = queue(page)
    assert len(added) == before + 1 and added[-1] == "queen", added

    # A duet: me in voice 1, the one without a phone in voice 2.
    type_into(page, "#search", "pytaj")
    page.until("the duet found", "document.querySelectorAll('#songs .song').length === 1")
    tap(page, "#songs .song")
    page.until("two voices", f"{text('#voices')}.includes({json.dumps(words['voice2'])})")
    page.js("[...document.querySelectorAll('#voices .chips')][1].querySelectorAll('button')"
            f".forEach(b => {{ if (b.textContent === {json.dumps(words['other'])}) b.click(); }})")
    page.until(f"{words['other']} in voice 2",
               "[...document.querySelectorAll('#voices .chips')][1].querySelectorAll('button.on').length === 1")
    fits(page, "who sings")
    page.picture(os.path.join(pictures, f"5-who-sings-{lang}.png"))
    tap(page, "#singLater")
    page.until("the duet added", f"!{shown('#songSheet')}")
    assert queue(page)[-1] == "duet"
    microphones(page, words, pictures, lang)
    queue_and_controls(page, words, pictures, lang)
    scores(page, words, pictures, lang)


def scores(page, words, pictures, lang):
    """Tonight's scores; one of my songs again."""
    tap(page, "nav.tabs button[data-tab=homeView]")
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


def controls(page):
    return page.js("fetch('/api/controls').then(r => r.json())")


def queue_and_controls(page, words, pictures, lang):
    """A song for an unnamed voice, the queue with its singers, a song moved up; then sound and game controls."""
    tap(page, "nav.tabs button[data-tab=songsView]")
    type_into(page, "#search", "waterloo")
    page.until("Waterloo found", "document.querySelectorAll('#songs .song').length === 1")
    tap(page, "#songs .song")
    page.until("a voice with its badge", shown("#songSheet") + " && document.querySelector('#voices .chips button .mb.striped') !== null")
    page.js("document.querySelector('#voices .chips button .mb.striped').parentElement.click()")
    page.until("the voice chosen", "document.querySelector('#voices .chips button.on .mb.striped') !== null")
    fits(page, "who sings, a voice")
    page.picture(os.path.join(pictures, f"5b-who-sings-a-voice-{lang}.png"))
    tap(page, "#singLater")
    page.until("Waterloo added", f"!{shown('#songSheet')}")
    tap(page, "nav.tabs button[data-tab=queueView]")
    page.until("the queue", shown("#queueView") + " && document.querySelectorAll('#queued .song').length >= 3"
               f" && {text('#queued')}.includes({json.dumps(words['voice1'])})"
               " && document.querySelector('#queued .who .mb.striped') !== null")
    fits(page, "queue")
    page.picture(os.path.join(pictures, f"9-queue-{lang}.png"))
    before = [song["id"] for song in controls(page)["queue"]]
    tap(page, "#queued .song:nth-child(2)")
    page.until("the song's sheet", shown("#queueSheet"))
    page.js(f"[...document.querySelectorAll('#queueSheet button')].find(b => b.textContent === {json.dumps(words['move_up'])}).click()")
    # The stand-in app keys its queue by song id, so a song queued twice moves as its first copy.
    expected = [before[1], before[0]] + before[2:] if len(set(before)) == len(before) else None
    order = "[...document.querySelectorAll('#queued .song')].map(row => row.dataset.id).join()"
    page.until("the song moved up", f"!{shown('#queueSheet')} && " + (f"{order} === {json.dumps(','.join(expected))}"
               if expected else f"{order} !== {json.dumps(','.join(before))}"))
    # A song with one track: our voices and everything; the duet adds music and the original singer.
    for song, tracks, sliders in [("queen", "one-track", 2), ("duet", "two-tracks", 4)]:
        tap(page, "nav.tabs button[data-tab=queueView]")
        page.until("the queue again", shown("#queueView"))
        tap(page, f"#queued .song[data-id={song}]")
        page.until("the song's sheet", shown("#queueSheet"))
        page.js(f"[...document.querySelectorAll('#queueSheet button')].find(b => b.textContent === {json.dumps(words['sing_now'])}).click()")
        tap(page, "nav.tabs button[data-tab=controlsView]")
        title = next(s["title"] for s in controls(page)["queue"] if s["id"] == song)
        page.until(f"the sound of {song}", shown("#soundPart") + " && " + shown("#seek")
                   + f" && document.querySelectorAll('#volumes input[type=range]').length === {sliders}"
                   + f" && {text('#ctlTitle')}.startsWith({json.dumps(title)})")
        fits(page, "sound")
        page.picture(os.path.join(pictures, f"10-sound-{tracks}-{lang}.png"))
    tap(page, "#parts button[data-part=gamePart]")
    page.until("the game", shown("#gamePart"))
    page.js("[...document.querySelectorAll('#speeds button')].find(b => b.textContent.startsWith('1') && b.textContent.includes('25')).click()")
    page.until("speed 1.25", "document.querySelector('#speeds button.on').textContent.includes('25')")
    page.js("(() => { const el = document.querySelector('#hiding'); el.value = 5;"
            " el.dispatchEvent(new Event('input')); el.dispatchEvent(new Event('change')); })()")
    page.until("every word hidden", "document.querySelector('#hiding').value === '5'"
               f" && {text('#hidingAbout')}.includes({json.dumps(words['all_hidden'])})"
               " && fetch('/api/controls').then(r => r.json()).then(c => c.lyricsHiding === 5)")
    tap(page, "#hideNotes")
    page.until("the notes hidden", "document.querySelector('#hideNotes').getAttribute('aria-pressed') === 'true'")
    fits(page, "game")
    page.picture(os.path.join(pictures, f"11-game-{lang}.png"))
    tap(page, "#hideNotes")
    page.until("the notes back", "document.querySelector('#hideNotes').getAttribute('aria-pressed') === 'false'")
    tap(page, "#parts button[data-part=soundPart]")


def mic_row(mic):
    return f"[...document.querySelectorAll('#mics .mr')][{mic - 1}]"


def microphones(page, words, pictures, lang):
    """Take a free microphone, name the voice in another, pass mine on, and answer "Is this yours?"."""
    me, other = words["me"], words["other"]
    # As the TV would see it: somebody without a name picked up 3, and 2 lies on the table (whoever had it took 1).
    for mic, to in [(3, 3), (2, 1), (1, 1)]:
        page.js("fetch('/api/mics', { method:'POST', headers:{ 'Content-Type':'application/json' },"
                f" body:JSON.stringify({{ action:'pass', mic:{mic}, to:{{ mic:{to} }} }}) }}).then(r => r.status)")
    tap(page, "nav.tabs button[data-tab=homeView]")
    page.until("a free microphone and a voice", f"{mic_row(2)}.textContent.includes({json.dumps(words['free'])})"
               f" && {mic_row(3)}.textContent.includes({json.dumps(words['nameless'])})")
    tap(page, '#mics button[data-mic="2"]')
    page.until("I hold microphone 2", f"{mic_row(2)}.textContent.includes({json.dumps(words['me_label'])})")
    fits(page, "microphones")
    page.picture(os.path.join(pictures, f"6-mics-{lang}.png"))
    tap(page, '#mics button[data-mic="3"]')
    page.until("who is that", shown("#micSheet") + " && " + shown("#micName"))
    type_into(page, "#micName", words["voice"])
    fits(page, "name a voice")
    page.picture(os.path.join(pictures, f"7-name-a-voice-{lang}.png"))
    tap(page, "#micSave")
    page.until("the voice has a name", f"!{shown('#micSheet')} && {mic_row(3)}.textContent.includes({json.dumps(words['voice'])})"
               f" && {text('#singers')}.includes({json.dumps(words['voice'])})")
    tap(page, '#mics button[data-mic="2"]')
    page.until("pass to", shown("#micSheet") + " && !" + shown("#micName"))
    page.js(f"[...document.querySelectorAll('#micPeople button')].find(b => b.textContent === {json.dumps(other)}).click()")
    page.until(f"{other} holds microphone 2", f"!{shown('#micSheet')} && {mic_row(2)}.textContent.includes({json.dumps(other)})")
    # Rename me; the TV then hears me in another microphone than it planned.
    page.js(f"[...document.querySelectorAll('#singers .it')].find(b => b.textContent.startsWith({json.dumps(me)})).click()")
    page.until("my name", shown("#sheet"))
    type_into(page, "#sheetName", words["heard"])
    tap(page, "#sheetSave")
    page.until("is this yours", shown("#mine") + f" && {text('#mineTitle')}.includes({json.dumps(words['ask'])})", seconds=15)
    fits(page, "is this yours")
    page.picture(os.path.join(pictures, f"8-is-this-yours-{lang}.png"))
    tap(page, "#mine .btn" + (".g" if words["answer"] == "not_mine" else ":not(.g)"))
    page.until("answered", f"!{shown('#mine')}")
    asked = page.js(f"fetch('/api/state?client=' + localStorage.getItem('sofa_client')).then(r => r.json()).then(s => s.askMine)")
    assert asked is None, asked


def main():
    base, pictures = sys.argv[1].rstrip("/"), sys.argv[2]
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
                run(page, base, lang, words, pictures)
                print(f"{lang}: joined, added somebody without a phone, a taken name refused, added a song and a duet,"
                      " took, named and passed microphones, answered \"Is this yours?\", moved a queued song, set speed and hiding")
        finally:
            page.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
