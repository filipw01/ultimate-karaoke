#!/usr/bin/env python3
"""A phone as a microphone, the whole way in a real browser with a made-up microphone.

    phone_mic_check.py <address of the tests' own songbook> <folder for the pictures> [--language pl] [--pin 4321] [--post] [--worklet]

The offer on People and microphones, the steps before the browser's warning, the secure page, the microphone, and sound that
arrives at the TV. `--post`: the WebSocket is refused and short requests carry it. `--worklet`: as a browser without
MediaStreamTrackProcessor reads the microphone, iPhones too. `--pin`: the party has this PIN. Works against the test's own
app only (tests/songbook/fake_app.rs), which writes the file "arrived" once it got enough sound.
"""

import sys
sys.dont_write_bytecode = True
import os
import tempfile
import time

from phone_check import Check, arguments
from parts_check import press
from sofa_check import Browser, browser, shown, type_into
from stage_check import NAMES, Stage


# What the page asks and reports about the microphone, and nothing else changed
TOLD = """window.TOLD = []; const fetched = fetch; window.fetch = (path, sent) => {
  if (String(path).startsWith('/api/phone-mic')) TOLD.push(JSON.parse(sent.body));
  return fetched(path, sent); };"""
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
    raise AssertionError(f"waited in vain until {what}: {page.js('document.body.innerText.slice(0, 600)')}")


def join(phone, pin):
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
    type_into(page, "#joinName", NAMES[phone.lang])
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


def whole_way(phone, folder, pin, post, worklet):
    page = phone.page
    join(phone, pin)
    press(page, 'nav.tabs [data-tab="homeView"]')
    press(page, "#peopleOpen")
    wait(page, "the phone is offered", shown("#useIt"))
    phone.picture("people")

    # The browser does not know the new page yet: what it will show is said first
    press(page, "#useIt")
    wait(page, "the steps", shown("#goOn"))
    assert "ready_failed" in reports(page), page.js("TOLD")
    phone.picture("steps")
    page.send("Security.enable")
    page.send("Security.setIgnoreCertificateErrors", {"ignore": True})
    press(page, "#goOn")
    wait(page, "the secure page asks", "location.protocol === 'https:' && " + shown("#turnOn"))
    assert page.js("location.hash") == "", "the token is gone from the address"
    assert not page.js(shown("#pinView")), "the PIN came with the token"
    phone.picture("turn-on")

    if post:
        refuse_socket(page, lambda: press(page, "#turnOn"))
    else:
        press(page, "#turnOn")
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
    press(page, 'nav.tabs [data-tab="homeView"]')
    press(page, "#peopleOpen")
    wait(page, "the phone among the microphones", "document.querySelector('#mics .pp-slot use[href=\\'#i-phone\\']') !== null")
    assert not page.js(shown("#useIt")), "once a microphone, it is not offered again"
    phone.picture("people-mine")


def main():
    post = "--post" in sys.argv and sys.argv.remove("--post") is None
    worklet = "--worklet" in sys.argv and sys.argv.remove("--worklet") is None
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
            page.send("Page.addScriptToEvaluateOnNewDocument", {"source": TOLD})
            phone = Stage(page, check, args.language or "en", args.pictures)
            phone.picture = lambda name, take=phone.picture: take("phone-mic-" + name)
            whole_way(phone, args.pictures, pin, post, worklet)
        finally:
            page.close()
    print("The whole way of a phone as a microphone is sound")
    return 0


if __name__ == "__main__":
    sys.exit(main())
