#!/usr/bin/env python3
"""A phone as a microphone, the whole way in a real browser with a made-up microphone.

    phone_mic_check.py <address of the tests' own songbook> <folder for the pictures> [--language pl] [--pin 4321] [--post] [--worklet] [--two]

The offer on the stage and on People and microphones, the steps before the browser's warning, coming back from it, the
secure page, the microphone, sound that arrives at the TV, the locked screen while singing, mute, weak Wi-Fi, a microphone
that is taken away, Stop, a refused microphone, and the word that all microphones are taken. `--post`: the WebSocket is refused and short requests carry it. `--worklet`: as a browser without
MediaStreamTrackProcessor reads the microphone, iPhones too. `--pin`: the party has this PIN. `--two`: it has two real
microphones. Works against the test's own
app only (tests/songbook/fake_app.rs), which writes the file "arrived" once it got enough sound.
"""

import sys
sys.dont_write_bytecode = True
import json
import os
import tempfile
import time

from phone_check import Check, arguments
from parts_check import mouse, place, press
from sofa_check import Browser, browser, pick_song, shown, type_into
from stage_check import NAMES, Stage


# What the page asks and reports about the microphone, and nothing else changed
TOLD = """window.TOLD = []; const fetched = fetch; window.fetch = (path, sent) => {
  if (String(path).startsWith('/api/phone-mic')) TOLD.push(JSON.parse(sent.body));
  return fetched(path, sent); };"""
# The battery is as full as the test says
BATTERY = """window.LEVEL = 1; navigator.getBattery = () => Promise.resolve({ charging: false, get level() { return window.LEVEL; } });"""
# A WebSocket that is refused, as some browsers refuse one to a certificate of one's own
NO_SOCKET = """self.WebSocket = class { static OPEN = 1; readyState = 3; close() {} constructor() { setTimeout(() => this.onclose({ code: 1006 }), 10); } };"""


def wait(page, what, expression, seconds=15):
    """As `page.until`, but a page that is being left is not an error."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            if page.js(expression):
                return
        except RuntimeError:
            pass
        time.sleep(0.1)
    raise AssertionError(f"waited in vain until {what}: {page.js('document.body.innerText.slice(-600)')}")


def turn_on(page):
    """The bar is under the sheet from the start: coming later, it would push the button up from under a finger."""
    wait(page, "the sheet stands", shown("#turnOn"))
    assert page.js("!el('stage').hidden"), "the sheet came before the bar under it"
    press(page, "#turnOn")


def to_people(page):
    """Tonight, then the microphones. Rows that have just moved take no tap for a moment (tonight.js: drawCalmly), so that it
    does not land on another one; they move when the evening's scores come. A person then taps again."""
    press(page, 'nav.tabs [data-tab="homeView"]')
    end = time.monotonic() + 15
    while not page.js(shown("#peopleView")):
        assert time.monotonic() < end, "People and microphones does not open"
        if page.js("el('homeView').style.pointerEvents === ''"):
            try:
                press(page, "#peopleOpen")
            except AssertionError:
                pass  # They moved between the look and the press
        time.sleep(0.1)


def join(phone, pin, name=None):
    """A new guest, through the PIN if the party has one."""
    page = phone.page
    page.go(phone.check.base + "/")
    page.js(f"localStorage.clear(); sessionStorage.clear(); localStorage.setItem('sofa_lang', '{phone.lang}')")
    page.go(phone.check.base + "/")
    if pin:
        wait(page, "the PIN is asked for", shown("#pinView"))
        type_into(page, "#pinInput", pin)
        press(page, "#pinSend")
    wait(page, "the join view", shown("#joinView") + f" && document.documentElement.lang === '{phone.lang}'")
    type_into(page, "#joinName", name or NAMES[phone.lang])
    press(page, "#joinSend")
    wait(page, "the songs", shown("#songs .song"))


def refuse_socket(page, turn_on):
    """The sender is a worker: it is stopped before its first line, and gets a WebSocket that is refused."""
    page.send("Target.setAutoAttach", {"autoAttach": True, "waitForDebuggerOnStart": True, "flatten": True})
    turn_on()
    mine, done = page.session, False
    end = time.monotonic() + 15
    while not done and time.monotonic() < end:
        page.js("1")
        for event in [one for one in page.events if one.get("method") == "Target.attachedToTarget"]:
            page.events.remove(event)
            page.session = event["params"]["sessionId"]
            if event["params"]["targetInfo"]["type"] == "worker":
                page.send("Runtime.evaluate", {"expression": NO_SOCKET})
                done = True
            page.send("Runtime.runIfWaitingForDebugger")
            page.session = mine
        time.sleep(0.05)
    assert done, "no worker came"
    page.send("Target.setAutoAttach", {"autoAttach": False, "waitForDebuggerOnStart": False, "flatten": True})


def reports(page):
    return [one.get("what") for one in page.js("TOLD") if one["action"] == "report"]


def ask(folder, what):
    """What no phone can do: the test does it, and takes the file away."""
    asked = os.path.join(folder, "do " + what)
    open(asked, "w").close()
    end = time.monotonic() + 10
    while os.path.exists(asked):
        assert time.monotonic() < end, "nobody did " + what
        time.sleep(0.05)


def hold(page, selector):
    """Pressed and kept for a second, as with a thumb."""
    wait(page, selector + " to be there", shown(selector))
    at = place(page, selector)
    mouse(page, "mousePressed", at)
    time.sleep(1.2)
    mouse(page, "mouseReleased", at)


def says(page, key):
    wait(page, key, shown("#lockSays") + f" && el('lockSays').textContent === t('{key}')")


def offered_on_the_stage(phone, folder):
    """No real microphone: the phone is offered where mine is missing. With a free one it is not."""
    page = phone.page
    ask(folder, "off")
    wait(page, "a list", "refresh().then(() => library !== null)")
    pick_song(page, page.js("library[0]"))
    press(page, "#singLater")
    wait(page, "added", "el('songSheet').hidden")
    # The whole stage again: it is one line while somebody types
    type_into(page, "#search", "")
    page.js("document.activeElement.blur(); scrollTo(0, 0)")
    wait(page, "the offer on the stage", shown("#stage #usePhone"))
    phone.picture("stage")
    during_the_song_before(phone)
    ask(folder, "on")
    wait(page, "no offer with a free microphone", "refresh().then(() => !document.querySelector('#stage #usePhone'))")


def during_the_song_before(phone):
    """While the song before mine runs is the best time: the offer is on its line."""
    page = phone.page
    page.js("call('/api/singers', { action:'add', name:'Kuba' }).then(() => call('/api/queue', { action:'add', songId:library[1][0], singers:[{ name:'Kuba' }], next:true, client }))"
            ".then(answer => answer.json()).then(({ id }) => call('/api/control', { action:'sing-now', songId:id }))")
    wait(page, "the song before runs", "refreshControls().then(() => el('stage').dataset.kind === 'singing')")
    # While its intro may be skipped that button has the place
    page.js("document.querySelector('#stage #skipIntro') && control({ action:'skip-lyrics' })")
    wait(page, "the offer while it runs", "refreshControls().then(() => " + shown("#stage #usePhone") + ")")
    assert page.js("el('stage').getBoundingClientRect().height") < 120, "it is still one line"
    phone.picture("during")
    page.js("call('/api/control', { action:'skip-song' })")
    wait(page, "my song is next", "refreshControls().then(() => el('stage').dataset.kind === 'next' && songToCome().title === library[0][1])")


def chosen_quietly(phone):
    """With a microphone in my hand the phone is only the last small choice where it is passed on."""
    page = phone.page
    press(page, '#mics button[data-key="do"][data-mic="1"]')
    wait(page, "the small choice", shown("#micPhone"))
    phone.picture("quiet")
    press(page, "#micSheet .hd .ib")
    wait(page, "closed", "el('micSheet').hidden")


def came_back(phone):
    """The warning was not passed: the page says that nothing happened."""
    page = phone.page
    press(page, "#goOn")
    wait(page, "the browser's warning", "location.protocol !== 'http:'")
    history = page.send("Page.getNavigationHistory")
    page.send("Page.navigateToHistoryEntry", {"entryId": history["entries"][history["currentIndex"] - 1]["id"]})
    wait(page, "asked whether it did not open", shown("#tryAgain"))
    phone.picture("came-back")
    press(page, "#stepsAgain")
    wait(page, "the steps once more", shown("#goOn"))


def singing(phone, folder):
    """While my song is on the page is dark and locked; it opens after the song."""
    page = phone.page
    to_songs(page)
    page.js("call('/api/control', { action:'sing-now', songId:controls.queue[0].id })")
    wait(page, "the song runs", "el('stage').dataset.kind === 'singing'")
    ask(folder, "song")
    wait(page, "locked", shown("#phoneLock"))
    says(page, "phone.hears")
    assert page.js("el('main').inert && el('dock').inert"), "nothing behind it takes a tap"
    wait(page, "a lock on the song's line", shown("#stage .ph-locked") + " && !document.querySelector('#stage #playPause')")
    wait(page, "the line and the tabs below", shown("nav.tabs") + " && el('phoneLock').getBoundingClientRect().bottom <= el('stage').getBoundingClientRect().top + 1")
    assert page.js("[...el('phoneLock').childNodes].every(one => one.nodeType === 1)"), page.js("el('phoneLock').innerText")
    phone.picture("locked")
    hold(page, "#phoneMute")
    says(page, "phone.muted")
    phone.picture("muted")
    hold(page, "#phoneSing")
    says(page, "phone.hears")
    ask(folder, "weak")
    says(page, "phone.weak")
    assert page.js(shown("#weakWhy"))
    phone.picture("weak")
    # A call takes the microphone: only a tap gets it back
    page.js("window.TAKEN = true; Object.defineProperty(MediaStreamTrack.prototype, 'muted', { get:() => window.TAKEN }); void 0")
    ask(folder, "song")
    says(page, "phone.not_heard")
    phone.picture("not-heard")
    page.js("void (window.TAKEN = false)")
    press(page, "#singOn")
    says(page, "phone.hears")
    # Paused from another phone: still one line, with its lock
    page.js("call('/api/control', { action:'pause' })")
    wait(page, "paused under the lock", "el('stage').dataset.kind === 'paused' && el('stage').classList.contains('small') && !document.querySelector('#stage .big') && " + shown("#stage .ph-locked"))
    page.js("call('/api/control', { action:'resume' })")
    wait(page, "it runs again", "el('stage').dataset.kind === 'singing'")
    hold(page, "#phoneUnlock")
    wait(page, "unlocked", "el('phoneLock').hidden && !el('dock').inert && " + shown("#toastDo"))
    wait(page, "the line says that it listens", "el('stage').textContent.includes(t('phone.still')) && " + shown("#stage #playPause"))
    phone.picture("unlocked")
    press(page, "#toastDo")
    wait(page, "locked again", shown("#phoneLock"))
    hold(page, "#phoneUnlock")
    wait(page, "unlocked again", "el('phoneLock').hidden")
    own_volume(phone)
    time.sleep(13)
    assert page.js("el('phoneLock').hidden"), "not before its time"
    wait(page, "locked again by itself", shown("#phoneLock"), 5)
    ask(folder, "over")
    wait(page, "open after the song", "el('phoneLock').hidden && !el('main').inert")
    # The song ends and the next one waits
    page.js("call('/api/control', { action:'skip-song' }).then(() => call('/api/queue', { action:'add', songId:library[1][0], singers:[{ name:state.me }], client }))")
    wait(page, "a song to come", "refresh().then(() => el('stage').dataset.kind === 'next')")
    to_people(page)


MINE = "state.mics.find(mic => mic.mine).mic"
# The knob of each microphone in the speakers, from 0 to 1, as the TV has it
KNOBS = "refreshControls().then(() => Object.fromEntries(controls.players.map(one => [one.id, one.mixKnob])))"


def own_volume(phone):
    """While I sing: unlocked, the song's line, Sound, and there is my own voice beside the voices of all."""
    page = phone.page
    before = page.js(KNOBS)
    press(page, "#stage .open")
    press(page, "#opened #openSound")
    slider = "#volumes [data-key='phone.mix'] input"
    wait(page, "my own slider", shown(slider))
    page.js(f"const range = document.querySelector({json.dumps(slider)}); range.value = 80; range.dispatchEvent(new Event('input')); range.dispatchEvent(new Event('change'))")
    mine = str(page.js(MINE))
    wait(page, "the TV has it", f"{KNOBS}.then(knobs => Math.abs(knobs[{mine}] - .8) < .01)")
    others = {mic: knob for mic, knob in page.js(KNOBS).items() if mic != mine}
    assert others == {mic: knob for mic, knob in before.items() if mic != mine}, "only my own"
    wait(page, "it stays there", f"document.querySelector({json.dumps(slider)}).value === '80'")
    phone.picture("own-mix")
    press(page, "#soundClose")
    page.js("closeOpened()")


def speaker_mix(phone, folder):
    """In the settings the place of a phone has the slider for the speakers, as a real microphone has, and no device."""
    page = phone.page
    mine = page.js(MINE)
    ask(folder, "settings")
    page.js("openTab('homeView'), openSub('roomView')")
    wait(page, "the settings", "!roomBusy && " + shown("#roomBody [data-page=microphones]"))
    press(page, "#roomBody [data-page=microphones]")
    for slot, name in ((mine, "phone"), (1, "real")):
        press(page, f".ev-mics [data-slot='{slot}']")
        row = f"[data-setting='{slot}.room_mix']"
        wait(page, "the slider for the speakers", shown(row + " input"))
        has_device = page.js(f"document.querySelector(\"[data-setting='{slot}.room_mics_device']\") !== null")
        assert has_device == (name == "real"), (name, has_device)
        value = f"Number(document.querySelector({json.dumps(row + ' input')}).value)"
        was = page.js(value)
        press(page, row + " .step:last-child")
        wait(page, "one step louder", f"!roomBusy && {value} === {was + 1}")
        page.js("readRoom().then(() => openRoom('microphones'))")
        press(page, f".ev-mics [data-slot='{slot}']")
        wait(page, "the TV has it", f"{value} === {was + 1}")
        page.js(f"document.querySelector({json.dumps(row)}).scrollIntoView({{ block:'center' }})")
        phone.picture("mix-" + name)
    ask(folder, "songs")
    page.js("openTab('homeView')")


def to_songs(page):
    """The list is laid out a moment after its tab is pressed, and a picture measures its buttons."""
    press(page, 'nav.tabs [data-tab="songsView"]')
    wait(page, "the songs laid out", "[...document.querySelectorAll('#songs .song button')].every(one => one.getBoundingClientRect().height > 0)")


def low_battery(phone):
    """Between songs the stage says that the phone runs low."""
    page = phone.page
    to_songs(page)
    page.js("window.LEVEL = .14; showStage()")
    wait(page, "told of the battery", shown("#lowBattery"))
    phone.picture("battery")
    page.js("window.LEVEL = 1; showStage()")
    wait(page, "no word of it", "!document.querySelector('#lowBattery')")
    to_people(page)


def opened_again(phone):
    """The page was closed: opened again it is the microphone it was, one tap and it listens."""
    page = phone.page
    # A slow phone or Wi-Fi: the songs, and so the bar with them, are a while on the way
    slow = page.send("Page.addScriptToEvaluateOnNewDocument", {"source": "const real = fetch; window.fetch = (url, how) => String(url).includes('/api/library')"
                     " ? new Promise(done => setTimeout(done, 1500)).then(() => real(url, how)) : real(url, how)"})["identifier"]
    page.go(page.js("location.origin + '/'"))
    wait(page, "asked to turn it on", shown("#turnOn"))
    before = page.js("TOLD.filter(one => one.what === 'mic_ok').length")
    page.send("Page.removeScriptToEvaluateOnNewDocument", {"identifier": slow})
    turn_on(page)
    wait(page, "the TV hears it again", shown("#phoneDone"))
    wait(page, "it listens", f"TOLD.filter(one => one.what === 'mic_ok').length > {before}")
    press(page, "#phoneDone")
    to_songs(page)
    wait(page, "the stage says so", "showStage() || " + shown("#phoneHeard"))
    phone.picture("again")
    to_people(page)


def stopped_refused_and_taken(phone, others):
    """Stop takes the microphone away; a phone that may not listen says how to allow it; all taken is said once."""
    page = phone.page
    wait(page, "Stop", shown("#stopPhone"))
    press(page, "#stopPhone")
    wait(page, "offered again", shown("#useIt"))
    assert not page.js('Boolean(document.querySelector(\'#mics use[href="#i-phone"]\'))')
    page.js("void (navigator.mediaDevices.getUserMedia = () => Promise.reject(new DOMException('', 'NotAllowedError')))")
    press(page, "#useIt")
    wait(page, "asked again", shown("#turnOn"))
    turn_on(page)
    wait(page, "how to allow it", shown("#withoutPhone"))
    assert "mic_refused" in reports(page), reports(page)
    phone.picture("refused")
    press(page, "#withoutPhone")
    wait(page, "closed", "el('phoneSheet').hidden")
    press(page, 'nav.tabs [data-tab="songsView"]')
    for mic, name in enumerate(others, 1):
        page.js(f"call('/api/singers', {{ action:'add', name:'{name}' }}).then(() => call('/api/mics', {{ action:'give', mic:{mic}, name:'{name}' }}))")
    wait(page, "all are taken", "refresh().then(() => el('toastText').textContent === t('phone.taken'))")
    phone.picture("taken")


def whole_way(phone, folder, pin, post, worklet, others):
    page = phone.page
    join(phone, pin)
    offered_on_the_stage(phone, folder)
    to_people(page)
    wait(page, "the phone is offered", shown("#useIt"))
    phone.picture("people")
    press(page, '#mics button[data-key="do"][data-mic="1"]')
    wait(page, "taken", "document.querySelector('#mics .pp-slot[data-slot=\\'1\\']').dataset.holder === state.me")
    chosen_quietly(phone)

    # The browser does not know the new page yet: what it will show is said first
    press(page, "#useIt")
    wait(page, "the steps", shown("#goOn"))
    assert "ready_failed" in reports(page), page.js("TOLD")
    phone.picture("steps")
    came_back(phone)
    page.send("Security.enable")
    page.send("Security.setIgnoreCertificateErrors", {"ignore": True})
    press(page, "#goOn")
    wait(page, "the secure page asks", "location.protocol === 'https:' && " + shown("#turnOn"))
    assert page.js("location.hash") == "", "the token is gone from the address"
    assert not page.js(shown("#pinView")), "the PIN came with the token"
    phone.picture("turn-on")

    if post:
        refuse_socket(page, lambda: turn_on(page))
    else:
        turn_on(page)
    wait(page, "the TV hears it", shown("#phoneDone") + " && el('phoneSheet').textContent.includes(t('phone.we_hear'))")
    phone.picture("hearing")
    end = time.monotonic() + 15
    while not os.path.exists(os.path.join(folder, "arrived")):
        assert time.monotonic() < end, "too little sound arrived"
        time.sleep(0.2)
    said = set(reports(page))
    expected = {"mic_ok", "worklet" if worklet else "direct", "post" if post else "socket_ok"}
    assert expected <= said and not {"mic_failed", "mic_refused", "no_secure_context"} & said, said
    assert post or "post" not in said, said

    press(page, "#phoneDone")
    to_people(page)
    wait(page, "the phone among the microphones", "document.querySelector('#mics .pp-slot use[href=\\'#i-phone\\']') !== null")
    assert not page.js(shown("#useIt")), "once a microphone, it is not offered again"
    phone.picture("people-mine")
    speaker_mix(phone, folder)
    to_people(page)
    singing(phone, folder)
    low_battery(phone)
    opened_again(phone)
    stopped_refused_and_taken(phone, others)


def main():
    post = "--post" in sys.argv and sys.argv.remove("--post") is None
    worklet = "--worklet" in sys.argv and sys.argv.remove("--worklet") is None
    two = "--two" in sys.argv and sys.argv.remove("--two") is None
    pin = None
    if "--pin" in sys.argv:
        at = sys.argv.index("--pin")
        pin = sys.argv.pop(at + 1)
        sys.argv.pop(at)
    args = arguments(pictures=True)
    program = browser()
    if not program:
        print("no headless browser: nothing checked", file=sys.stderr)
        return 2
    check = Check(args)
    # No song is picked here, and with a PIN the list could not be read before it is typed
    check.songs = lambda: ([], [])
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        page = Browser(program, profile, "--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream")
        try:
            page.open_page()
            if worklet:
                page.send("Page.addScriptToEvaluateOnNewDocument", {"source": "delete window.MediaStreamTrackProcessor"})
            page.send("Page.addScriptToEvaluateOnNewDocument", {"source": TOLD + BATTERY})
            phone = Stage(page, check, args.language or "en", args.pictures)
            phone.picture = lambda name, take=phone.picture: take("phone-mic-" + name)
            whole_way(phone, args.pictures, pin, post, worklet, ["Kuba", "Basia", "Tomek"][:2 if two else 3])
        finally:
            page.close()
    print("The whole way of a phone as a microphone is sound")
    return 0


if __name__ == "__main__":
    sys.exit(main())
