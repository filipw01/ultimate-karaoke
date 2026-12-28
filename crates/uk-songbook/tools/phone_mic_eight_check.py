#!/usr/bin/env python3
"""Eight phones are microphones at once, and a ninth is told that all places are taken.

    phone_mic_eight_check.py <address of the tests' own songbook> <folder for the pictures> [--language pl]

One browser with a made-up microphone and a page of its own storage for every phone. The warning before the secure page is
the business of phone_mic_check.py: here its certificate is simply taken. Works against the test's own app only, which has
no real microphone, and writes the file "arrived" once it got enough sound.
"""

import sys
sys.dont_write_bytecode = True
import os
import tempfile
import time

from phone_check import Check, arguments
from parts_check import press
from sofa_check import HEIGHT, WIDTH, Browser, browser, shown
from stage_check import Stage
from phone_mic_check import ask, join, says, turn_on, wait

NAMES = ["Ania", "Basia", "Celina", "Darek", "Ela", "Franek", "Gosia", "Heniek", "Iza"]


def another_phone(page):
    """A page that shares nothing with the others, as another phone."""
    context = page.send("Target.createBrowserContext", session=False)["browserContextId"]
    target = page.send("Target.createTarget", {"url": "about:blank", "browserContextId": context}, session=False)["targetId"]
    page.session = page.send("Target.attachToTarget", {"targetId": target, "flatten": True}, session=False)["sessionId"]
    page.send("Emulation.setDeviceMetricsOverride", {"width": WIDTH, "height": HEIGHT, "deviceScaleFactor": 2, "mobile": True})
    page.send("Emulation.setTouchEmulationEnabled", {"enabled": True})
    page.send("Page.enable")
    return page.session


def asks_for_it(phone, name):
    page = phone.page
    join(phone, None, name)
    press(page, 'nav.tabs [data-tab="homeView"]')
    press(page, "#peopleOpen")
    wait(page, "the phone is offered", shown("#useIt"))
    press(page, "#useIt")


def eight(phone, folder):
    page, phones = phone.page, []
    for name in NAMES[:8]:
        phones.append(another_phone(page))
        asks_for_it(phone, name)
        wait(page, "the secure page asks", "location.protocol === 'https:' && " + shown("#turnOn"))
        turn_on(page)
        wait(page, name + " is heard", shown("#phoneDone") + " && el('phoneSheet').textContent.includes(t('phone.we_hear'))")
        press(page, "#phoneDone")
    end = time.monotonic() + 30
    while not os.path.exists(os.path.join(folder, "arrived")):
        assert time.monotonic() < end, "too little sound arrived"
        time.sleep(0.2)

    ask(folder, "full")
    another_phone(page)
    asks_for_it(phone, NAMES[8])
    wait(page, "all places are taken", "el('toastText').textContent === t('phone.full')")
    assert page.js("location.protocol") == "http:", "no way to the secure page for the ninth"
    phone.picture("eight-full")

    ask(folder, "song")
    for session in phones:
        page.session = session
        wait(page, "locked", shown("#phoneLock"))
        says(page, "phone.hears")
    phone.picture("eight-locked")
    ask(folder, "over")
    for session in phones:
        page.session = session
        wait(page, "open again", "el('phoneLock').hidden")
        press(page, 'nav.tabs [data-tab="homeView"]')
        press(page, "#peopleOpen")
        wait(page, "eight phones, one of them this", "refresh().then(() => document.querySelectorAll('#mics use[href=\\'#i-phone\\']').length === 8"
             " && document.querySelectorAll('#stopPhone').length === 1)")
    phone.picture("eight-people")


def main():
    args = arguments(pictures=True)
    program = browser()
    if not program:
        print("no headless browser: nothing checked", file=sys.stderr)
        return 2
    check = Check(args)
    check.songs = lambda: ([], [])
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        page = Browser(program, profile, "--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", "--ignore-certificate-errors")
        try:
            page.open_page()
            phone = Stage(page, check, args.language or "en", args.pictures)
            phone.picture = lambda name, take=phone.picture: take("phone-mic-" + name)
            eight(phone, args.pictures)
        finally:
            page.close()
    print("Eight phones as microphones are sound")
    return 0


if __name__ == "__main__":
    sys.exit(main())
