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
    ("en", {"me": "Ania", "other": "Tomek", "voice": "Kasia", "heard": "Ewa", "answer": "not_mine"}),
    ("pl", {"me": "Ola", "other": "Zosia", "voice": "Kuba", "heard": "Iga", "answer": "mine"}),
]


def song_row(song):
    return f"#songs .song[data-id={json.dumps(song[0])}]"


def find_song(page, song):
    """Searched by its title; the list shows titles and artists apart, a few of each until the group is opened."""
    type_into(page, "#search", song[1])
    row = f"document.querySelector({json.dumps(song_row(song))})"
    if not page.js(row + " !== null"):
        group = page.js(f"SongSearch.where(charts.get({json.dumps(song[0])}), el('search').value)")
        page.js(f"document.querySelector('#songs .sh[data-group={group}][aria-expanded=false]')?.click()")
    page.until(f"{song[1]} in the list", f"(() => {{ if (!{row}) scrollTo(0, document.body.scrollHeight); return {row} !== null; }})()")


def pick_song(page, song):
    find_song(page, song)
    tap(page, song_row(song) + " .open")
    page.until(f"the sheet of {song[1]}", shown("#songSheet") + f" && song[0] === {json.dumps(song[0])}")


def settled(page):
    """After a change the stage takes no tap for a second."""
    page.until("the stage takes a tap", "isSettled()")


def stage(page, kind):
    page.until(f"the stage: {kind}", f"refreshControls().then(() => el('stage').dataset.kind === '{kind}')", seconds=15)
    settled(page)


def open_stage(page):
    """Everything about the song on the TV, or the next one."""
    settled(page)
    tap(page, "#stage .open")
    page.until("the opened song", shown("#opened"))


# Who is chosen, and in a duet their voice, as the list of "Who sings?" shows it.
CHOSEN = ("Array.from(document.querySelectorAll('#voices > div'))"
          ".filter(row => row.querySelector('.pick').getAttribute('aria-checked') === 'true')")
CHOSEN_NAMES = CHOSEN + ".map(row => row.dataset.person)"
CHOSEN_VOICES = CHOSEN + ".map(row => [row.dataset.person, Number(row.querySelector('.seg .on').dataset.voice)])"


def person(name):
    return f'#voices [data-person="{name}"]'


def open_who(page, button="#whoSings"):
    tap(page, button)
    page.until("who sings", shown("#whoSheet"))


def browser():
    found = os.environ.get("SOFA_BROWSER")
    if found:
        return found
    pattern = os.path.expanduser("~/.cache/ms-playwright/chromium_headless_shell-*/chrome-linux/headless_shell")
    found = sorted(glob.glob(pattern))
    return found[-1] if found else None


class Browser:
    """One browser over --remote-debugging-pipe: JSON messages ending in a zero byte, fd 3 in, fd 4 out."""

    def __init__(self, program, profile, *more):
        to_browser_r, self.to_browser = os.pipe()
        self.from_browser, from_browser_w = os.pipe()
        os.set_inheritable(to_browser_r, True)
        os.set_inheritable(from_browser_w, True)

        def fds():
            os.dup2(to_browser_r, 3)
            os.dup2(from_browser_w, 4)

        args = [program, "--remote-debugging-pipe", "--no-first-run", "--no-default-browser-check", "--mute-audio",
                "--disable-gpu", f"--user-data-dir={profile}", *more, "about:blank"]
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
        self.slow()

    def slow(self):
        """A guest's phone is slower than this computer: SOFA_CPU_SLOW=6 makes the page six times slower."""
        rate = float(os.getenv("SOFA_CPU_SLOW") or 1)
        if rate > 1:
            self.send("Emulation.setCPUThrottlingRate", {"rate": rate})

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
                code = self.js(f"el('{self.feature}Error').dataset.code")
                if code == "later":
                    raise Later(self.feature)
                if code:
                    raise AssertionError(f"{what}: {code}")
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


def type_into(page, selector, value):
    page.js(f"(() => {{ const el = document.querySelector({json.dumps(selector)}); el.focus(); el.value = {json.dumps(value)};"
            " el.dispatchEvent(new Event('input')); })()")


def tap(page, selector):
    page.js(f"document.querySelector({json.dumps(selector)}).click()")


def fits(page, step, width=WIDTH):
    wide = page.js("Math.max(document.documentElement.scrollWidth, document.body.scrollWidth)")
    assert wide <= width, f"{step}: {wide} px wide on a {width} px screen"


def run(page, check, lang, words, pictures):
    base = check.base
    page.go(base + "/")
    page.js(f"localStorage.clear(); sessionStorage.clear(); localStorage.setItem('sofa_lang', '{lang}')")
    page.go(base + "/")
    page.until("the join view", shown("#joinView") + f" && document.documentElement.lang === '{lang}'")
    fits(page, "join")
    page.picture(os.path.join(pictures, f"1-join-{lang}.png"))

    type_into(page, "#joinName", "  " + words["me"] + " ")
    tap(page, "#joinSend")
    page.until("the songs, the home screen", shown("#songsView"))
    tap(page, "nav.tabs button[data-tab=homeView]")
    tap(page, "#peopleOpen")
    page.until("the singers", shown("#peopleView") + " && " + shown(f'#singers .me[data-singer="{words["me"]}"]'))

    tap(page, "#addSinger")
    page.until("the sheet", shown("#sheet"))
    type_into(page, "#sheetName", words["other"])
    tap(page, "#sheetSave")
    page.until("singer without a phone", f"!{shown('#sheet')} && " +
               shown(f'#singers [data-singer="{words["other"]}"][data-phone=false]'))
    fits(page, "singers")
    page.picture(os.path.join(pictures, f"2-singers-{lang}.png"))

    tap(page, "#addSinger")
    type_into(page, "#sheetName", words["me"].upper())
    tap(page, "#sheetSave")
    page.until("the name is refused", shown("#sheetError[data-code=taken]"))
    fits(page, "refused")
    page.picture(os.path.join(pictures, f"3-taken-{lang}.png"))
    tap(page, "#sheetClose")

    # Songs: search, then "I'll sing this" for me, next.
    tap(page, "nav.tabs button[data-tab=songsView]")
    page.until("the songs", shown("#songsView") + " && " + shown("#songs .song"))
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
        make_song(page, pictures, lang)
    except Later:
        check.skip("making a song")
    finally:
        page.feature = None
    tap(page, "#makeClose")
    singles, duets = check.songs()
    pick_song(page, singles[0])
    assert page.js("chosen.length") > 0, "somebody is proposed"
    choose_only_me(page, words, False)
    for value in ("Hard", ""):
        page.js(f"""(() => {{ const level = document.querySelector({json.dumps(person(words["me"]) + " .level")});
                level.value = "{value}"; level.dispatchEvent(new Event("change")); }})()""")
        page.until("level saved", f"(state.singers.find(person => person.name === state.me).difficulty || '') === {json.dumps(value)}"
                   " && !document.querySelector('.level').disabled")
    tap(page, "#whoClose")
    before = check.queue()
    tap(page, "#singNext")
    page.until("the song added", f"!{shown('#songSheet')}")
    solo = check.added(before, singles[0])

    # A duet: me in voice 1, the one without a phone in voice 2.
    before = check.queue()
    pick_song(page, duets[0])
    choose_only_me(page, words, True)
    second = person(words["other"])
    tap(page, second + " .pick")
    page.until("both sing", f"{CHOSEN}.length === 2")
    tap(page, second + ' [data-voice="1"]')
    page.until("one in each voice", f"JSON.stringify({CHOSEN_VOICES}.sort((a, b) => a[1] - b[1])) === "
               + json.dumps(json.dumps([[words["me"], 0], [words["other"], 1]], separators=(",", ":"), ensure_ascii=False)))
    descriptions = duets[0][8] or [None, None]
    expected = [name or page.js(f"t('sofa.voice', {i + 1})") for i, name in enumerate(descriptions)]
    for name in (words["me"], words["other"]):
        parts = f"Array.from(document.querySelectorAll({json.dumps(person(name) + ' [data-voice]')}), b => b.textContent)"
        assert page.js(parts) == expected, page.js(parts)
    if check.strict:
        assert all(descriptions)
        assert page.js("Array.from(document.querySelectorAll('#voices [data-voice]')).every(b => b.scrollWidth <= b.clientWidth)"), "a part's name is cut"
    fits(page, "who sings")
    page.picture(os.path.join(pictures, f"5-who-sings-{lang}.png"))
    tap(page, "#whoClose")
    tap(page, "#singLater")
    page.until("the duet added", f"!{shown('#songSheet')}")
    duet = check.added(before, duets[0])
    # Exercise reordering before a voice can consume the solo. Restore it as next.
    move_and_restore(page, check)
    slots = [m["mic"] for m in check.api("state")["mics"] if m["usable"]]
    page.js("refresh()")
    assert page.js("Array.from(document.querySelectorAll('#mics button[data-mic]'), b => Number(b.dataset.mic))") == slots
    if len(slots) >= 3 and check.between_songs():
        microphones(page, words, pictures, lang, check, slots)
    else:
        check.skip("microphone actions and voice", "need three active microphones between songs")
    queue_and_controls(page, pictures, lang, check, solo, duet, singles, duets, slots)
    if check.strict:
        last_sung(page, words, pictures, lang, singles[0], duets[0])
    scores(page, words, pictures, lang, check)


def choose_only_me(page, words, duet):
    # Everybody is chosen at first.
    open_who(page)
    page.js(f"while ({CHOSEN}.length) {CHOSEN}[0].querySelector('.pick').click()")
    tap(page, person(words["me"]) + " .pick")
    if duet:
        tap(page, person(words["me"]) + ' [data-voice="0"]')


def last_sung(page, words, pictures, lang, solo, duet):
    tap(page, "nav.tabs button[data-tab=songsView]")
    page.js("refresh()")
    pick_song(page, duet)
    open_who(page)
    # Not the last line-up: everybody, one voice after the other
    wanted = page.js("state.duetDefaults.map(one => one.name)")
    assert wanted[0] == words["heard"] and len(wanted) == page.js("Math.min(4, state.singers.length)") > 2, wanted
    on = page.js(CHOSEN_VOICES)
    assert dict(on).keys() == set(wanted), on
    assert sorted(voice for _, voice in on) == sorted(at % 2 for at in range(len(wanted)))
    assert dict(on)[words["heard"]] == 0
    fits(page, "last duet")
    page.picture(os.path.join(pictures, f"14-last-duet-{lang}.png"))
    tap(page, "#voices .pick[aria-checked=true]")
    assert page.js(CHOSEN + ".length") == len(wanted) - 1
    page.js("closeSong()")
    pick_song(page, solo)
    open_who(page)
    assert sorted(page.js(CHOSEN_NAMES)) == sorted(wanted)
    page.js("closeSong()")


def room(page, pictures, lang):
    tap(page, "nav.tabs button[data-tab=homeView]")
    tap(page, "#roomOpen")
    page.until("Room reply", "!roomBusy")
    page.until("all settings pages", "document.querySelectorAll('#roomBody [data-page]').length === 11")
    fits(page, "room")
    page.picture(os.path.join(pictures, f"13-room-{lang}.png"))
    tap(page, "[data-page=microphones]")
    page.until("microphone setup", shown("[data-setting='1.room_color'] [role=radio][aria-checked=true]"))
    fits(page, "microphone setup")
    page.js("""var markPick = document.querySelector("[data-setting='1.room_mark'] select");
               markPick.value = "ring"; markPick.dispatchEvent(new Event("change"))""")
    page.until("mark saved", """!roomBusy && document.querySelector("[data-setting='1.room_mark'] select").value === 'ring'""")
    tap(page, "#roomBack")
    page.until("sound settings", "document.querySelector('[data-page=sound]') !== null")
    tap(page, "[data-page=sound]")
    fits(page, "sound")
    initial = page.js("Number(document.querySelector('#roomBody input[type=range]').value)")
    tap(page, "#roomBody .step:last-child")
    page.until("one step higher", f"!roomBusy && document.querySelector('#roomBody input[type=range]').value === '{initial+1}'")
    tap(page, "#roomBody .step:first-child")
    page.until("one step lower", f"!roomBusy && document.querySelector('#roomBody input[type=range]').value === '{initial}'")
    tap(page, "#roomBack")
    page.until("back to room", "document.querySelector('[data-page=game]') !== null")
    tap(page, "[data-page=game]")
    was_on = page.js("document.querySelector('#roomBody .sw').getAttribute('aria-pressed') === 'true'")
    tap(page, "#roomBody .sw")
    page.until("toggle saved", "!roomBusy && document.querySelector('#roomBody .sw').getAttribute('aria-pressed') === '" + ("true" if not was_on else "false") + "'")


def make_song(page, pictures, lang):
    tap(page, "#makeChip")
    type_into(page, "#makeQuery", "Home Song")
    tap(page, "#makeFind")
    page.until("search reply", "!makingRequest", seconds=30)
    page.until("video found", shown("#makeOptions"))
    tap(page, "#wordsFrom button:last-child")
    type_into(page, "#makeWords", "A test line")
    fits(page, "make a song")
    tap(page, "#makeStart")
    page.until("making", shown("#makeStop") + " && document.querySelectorAll('#makeProgress .ev-stp').length === 5")
    fits(page, "making")
    page.picture(os.path.join(pictures, f"15-making-{lang}.png"))
    tap(page, "#makeStop")
    page.until("stopped", "!" + shown("#makeStop") + " && " + shown("#makeProgress[data-step=stopped]"))


def end_of_the_queue_first(page):
    """The end of the queue is the first choice, in the highlighted colour at the thumb's side; singing it next is the plain one."""
    look = page.js("""['singLater', 'singNext'].map(id => {
        const button = el(id), style = getComputedStyle(button), box = button.getBoundingClientRect(), text = button.querySelector('[data-t]') || button;
        return { text:text.textContent === t(text.dataset.t), left:box.left, top:box.top, colour:style.backgroundColor };
    })""")
    later, following = look
    assert later["text"] and following["text"] and later["left"] > following["left"] and later["top"] == following["top"], look
    assert later["colour"] == "rgb(255, 138, 61)" and following["colour"] != later["colour"], look


def scores(page, words, pictures, lang, check):
    """Tonight's scores; one of my songs again."""
    tap(page, "nav.tabs button[data-tab=homeView]")
    if not check.strict:
        page.js("refreshTonight()")
        fits(page, "tonight")
        page.picture(os.path.join(pictures, f"12-tonight-{lang}.png"))
        tap(page, "#sungOpen")
        page.until("what was sung", shown("#sungView") + " && document.querySelector('#sungWho button') !== null")
        fits(page, "sung tonight")
        if not page.js("document.querySelector('#sungSongs button.open') !== null"):
            check.skip("sing again", "no matching scored song after skipping")
            return
        tap(page, "#sungSongs button.open")
        page.until("the song again", shown("#songSheet"))
        end_of_the_queue_first(page)
        page.js("closeSong()")
        return
    page.until("the scores", shown("#homeView") + " && document.querySelectorAll('#scores .ev-rank').length === 4"
               " && document.querySelector('#scores .ev-rank.me') !== null"
               f" && state.me === {json.dumps(words['heard'])}"
               " && document.querySelector('#scores .mb.striped') !== null")
    page.picture(os.path.join(pictures, f"12-tonight-{lang}.png"))
    tap(page, "#sungOpen")
    page.until("the songs", shown("#sungWho"))
    tap(page, "#sungWho button:last-child")
    page.until("only mine", "document.querySelectorAll('#sungSongs .song').length === 2")
    assert page.js("document.querySelector('#sungSongs .part')?.textContent") == check.songs()[1][0][8][0 if lang == "en" else 1]
    fits(page, "only mine")
    tap(page, "#sungSongs button.open")
    page.until("the song again", shown("#songSheet") + f" && chosen.some(pick => pick.name === {json.dumps(words['heard'])})")
    end_of_the_queue_first(page)
    tap(page, "#songSheet")
    page.js("closeSong()")


def unnamed_voice(page, check, singles, pictures, lang):
    tap(page, "nav.tabs button[data-tab=songsView]")
    pick_song(page, singles[1])
    open_who(page)
    mark = ".striped" if check.strict else ""
    voice = "#voices > div:not([data-slot='']) .pick"
    page.until("a voice with its badge", shown(voice + " .mb" + mark))
    if page.js("chosen.length === 4"):
        tap(page, "#voices .pick[aria-checked=true]")
    if page.js(f"document.querySelector({json.dumps(voice)}).getAttribute('aria-checked') === 'false'"):
        tap(page, voice)
    page.until("the voice chosen", shown(voice + "[aria-checked=true] .mb" + mark))
    fits(page, "who sings, a voice")
    page.picture(os.path.join(pictures, f"5b-who-sings-a-voice-{lang}.png"))
    tap(page, "#whoAdd")
    page.until("unnamed voice added", f"!{shown('#songSheet')} && !{shown('#whoSheet')}")


def queue_action(page, entry, action):
    row = f"#queued .entry[data-id={json.dumps(entry)}]"
    page.until("it is in the queue", "refreshControls().then(() => " + shown(row) + ")")
    if not page.js(shown(row + " .acts")):
        tap(page, row + " .open")
    page.until("what can be done", shown(f"{row} [data-act={action}]"))
    tap(page, f"{row} [data-act={action}]")


def move_and_restore(page, check):
    """The second goes up, and is the next one then; from the stage it is moved back."""
    tap(page, "nav.tabs button[data-tab=queueView]")
    before = [entry["id"] for entry in check.queue()]
    if len(before) < 2:
        check.skip("move up", "fewer than two queue entries")
        return
    in_order = lambda ids: f"refreshControls().then(() => JSON.stringify(controls.queue.map(row => row.id)) === {json.dumps(json.dumps(ids, separators=(',', ':'), ensure_ascii=False))})"
    queue_action(page, before[1], "up")
    page.until("moved up", in_order([before[1], before[0]] + before[2:]))
    if page.js("songToCome()?.entry") == before[1]:
        open_stage(page)
        settled(page)
        tap(page, "#nextLater")
    else:
        queue_action(page, before[1], "down")
    page.until("moved down", in_order(before))
    page.js("closeOpened()")


def queue_and_controls(page, pictures, lang, check, solo, duet, singles, duets, slots):
    with_voice = len(singles) > 1 and any(m["unnamedVoice"] for m in check.api("state")["mics"])
    if with_voice:
        unnamed_voice(page, check, singles, pictures, lang)
    elif len(slots) >= 3:
        check.skip("unnamed voice", "need another solo and an unnamed voice")
    tap(page, "nav.tabs button[data-tab=queueView]")
    page.js("refreshControls()")
    page.until("the queue", shown("#queueView") + " && " + shown("#queued .entry[data-duet=true]"))
    if with_voice:
        page.until("unnamed badge", shown("#queued .who .mb" + (".striped" if check.strict else "")))
    if check.strict:
        lines = page.js("Array.from(document.querySelectorAll('#queued .entry[data-duet=true] .who .part'), b => b.textContent)")
        assert len(lines) == 2 and all(part in line for part, line in zip(duets[0][8], lines)), lines
    fits(page, "queue")
    page.picture(os.path.join(pictures, f"9-queue-{lang}.png"))
    seen = set()
    for entry in (solo, duet):
        tap(page, "nav.tabs button[data-tab=queueView]")
        if entry is duet and check.strict:
            # As the TV loads it: it waits for its singers, and the phones see the plan
            check.load(entry)
            check.loaded(entry)
            page.js("refresh()")
            page.js("scrollTo(0, 0)")
            stage(page, "next")
            open_stage(page)
            lines = page.js("Array.from(document.querySelectorAll('#opened .takes small'), b => b.textContent)")
            assert len(lines) == 2 and all(part in line for part, line in zip(duets[0][8], lines)), lines
            settled(page)
            tap(page, "#opened #startNext")
            page.until("it starts", "refreshControls().then(() => isRunning())")
        elif check.needs_load(entry):
            page.js("refreshControls()")
            if page.js(f"songToCome()?.entry === {json.dumps(entry['id'])}"):
                page.js("scrollTo(0, 0)")
                page.until("the stage's Start", "['next', 'rate'].includes(stageKind()) && " + shown("#startNext"))
                settled(page)
                tap(page, "#startNext")
            else:
                queue_action(page, entry["id"], "now")
            page.until("it starts", f"refreshControls().then(() => controls.title === {json.dumps(entry['title'])} && isRunning())")
        running = check.start(entry)
        page.js("closeSheets(); scrollTo(0, 0); refreshControls()")
        stage(page, "singing")
        sound(page, running, seen, pictures, lang)
        if entry is duet:
            game(page, pictures, lang)
            if check.strict:
                lines = page.js("openMore(), Array.from(document.querySelectorAll('#duetLine .part'), b => b.textContent)")
                assert len(lines) == 2 and all(part in line for part, line in zip(duets[0][8], lines)), lines
        page.js("closeSheets(); closeOpened()")
        check.stop(entry)

    # Vocal parts and separate audio tracks are independent. Probe other local tracks if necessary.
    if not check.strict and len(seen) < 2:
        for row in singles[1:] + duets[1:]:
            check.api("control", action="load", songId=row[0])
            entry = {"title": row[1], "artist": row[2]}
            loaded = check.loaded(entry)
            if loaded["hasTrackMix"] not in seen:
                check.start(entry)
                stage(page, "singing")
                sound(page, loaded, seen, pictures, lang)
                page.js("closeSheets(); closeOpened()")
                check.stop(entry)
                break
            check.stop(entry)
    if len(seen) != 2:
        check.skip("volume layout", "no separate stems" if True not in seen else "no single-track song")


def sound(page, loaded, seen, pictures, lang):
    separate = loaded["hasTrackMix"]
    seen.add(separate)
    sliders = 4 if separate else 2
    tracks = "two-tracks" if separate else "one-track"
    title = loaded["title"]
    if not page.js(shown("#opened")):
        open_stage(page)
    page.until("the time line", shown("#seek"))
    tap(page, "#openSound")
    page.until(f"the sound of {title}", shown("#soundSheet")
               + f" && document.querySelectorAll('#volumes input[type=range]').length === {sliders}"
               + f" && controls.title === {json.dumps(title)} && controls.playback === 'playing'")
    fits(page, "sound")
    page.picture(os.path.join(pictures, f"10-sound-{tracks}-{lang}.png"))


def game(page, pictures, lang):
    tap(page, "#soundClose")
    tap(page, "#openMore")
    page.until("more for this song", shown("#moreSheet"))
    tap(page, '#speeds button[data-speed="1.25"]')
    page.until("speed 1.25", shown('#speeds button.on[data-speed="1.25"]'))
    page.js("(() => { const el = document.querySelector('#hiding'); el.value = 5;"
            " el.dispatchEvent(new Event('input')); el.dispatchEvent(new Event('change')); })()")
    page.until("every word hidden", "document.querySelector('#hiding').value === '5'"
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
    tap(page, "#moreClose")


def microphones(page, words, pictures, lang, check, slots):
    """Take a free microphone, name the voice in another, pass mine on, and answer "Is this yours?"."""
    me, other = words["me"], words["other"]
    first, second, third = slots[:3]
    def still_waiting():
        if check.between_songs():
            return True
        page.js("closeMic()")
        check.skip("microphone setup", "song already started")
        return False

    for mic, to in [(third, third), (second, first), (first, first)]:
        if not still_waiting():
            return
        check.api("mics", action="pass", mic=mic, to={"mic": to})
    page.js("refresh()")
    tap(page, "nav.tabs button[data-tab=homeView]")
    tap(page, "#peopleOpen")
    free = f'#mics [data-slot="{second}"][data-holder=""][data-unnamed=false]'
    nameless = f'#mics [data-slot="{third}"][data-unnamed=true]'
    page.until("a free microphone and a voice", shown(free) + " && " + shown(nameless))
    if not still_waiting():
        return
    tap(page, free + ' button[data-mic]')
    page.until("I hold the microphone", shown(f'#mics [data-slot="{second}"][data-holder="{me}"]'))
    fits(page, "microphones")
    page.picture(os.path.join(pictures, f"6-mics-{lang}.png"))
    tap(page, f'#mics button[data-mic="{third}"]')
    page.until("who is that", shown("#micSheet") + " && " + shown("#micName"))
    type_into(page, "#micName", words["voice"])
    fits(page, "name a voice")
    page.picture(os.path.join(pictures, f"7-name-a-voice-{lang}.png"))
    if not still_waiting():
        return
    tap(page, "#micSave")
    page.until("the voice has a name", f"!{shown('#micSheet')} && " +
               shown(f'#mics [data-slot="{third}"][data-holder="{words["voice"]}"]') + " && " +
               shown(f'#singers [data-singer="{words["voice"]}"]'))
    tap(page, f'#mics button[data-mic="{second}"]')
    page.until("pass to", shown("#micSheet") + " && !" + shown("#micName"))
    if not still_waiting():
        return
    tap(page, f'#micPeople [data-singer="{other}"]')
    page.until("passed", f"!{shown('#micSheet')} && " + shown(f'#mics [data-slot="{second}"][data-holder="{other}"]'))
    # The strict fixture listens after a rename. A live run must supply its own voice.
    tap(page, f'#singers [data-singer="{me}"]')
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
    page.until("is this yours", shown("#mine") + " && state.askMine !== null", seconds=15)
    fits(page, "is this yours")
    page.picture(os.path.join(pictures, f"8-is-this-yours-{lang}.png"))
    settled(page)
    tap(page, "#mineNo" if words["answer"] == "not_mine" else "#mineYes")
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
