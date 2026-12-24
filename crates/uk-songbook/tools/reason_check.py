#!/usr/bin/env python3
"""Why a song does not load, on a phone whose language is not the TV's, in a real browser.

    reason_check.py --language pl <address of a private songbook> <folder for the pictures>

The songbook's app loads no song, for two reasons that it says in the other language: a video that is gone, and a file, a.mp3.
"""
import sys
sys.dont_write_bytecode = True
from parts_check import press
from phone_check import Check, arguments
from sofa_check import Browser, browser, stage
from stage_check import BENT, MESSAGE, NAMES, Stage

import json
import os
import tempfile

LANGUAGES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../languages")


def reasons(lang):
    with open(os.path.join(LANGUAGES, lang + ".json"), encoding="utf-8") as file:
        texts = json.load(file)
    return [texts["error.unavailable"], texts["check.audio_missing"].replace("{0}", "a.mp3")]


def check(phone, lang):
    page = phone.page
    phone.screen(360, 640)
    phone.open()
    song = phone.singles[0][0]
    phone.check.api("queue", action="add", client="somebodyelse", songId=song, singers=[{"name": NAMES[lang]}], next=False)
    stage(page, "next")
    press(page, "#startNext")
    said = json.dumps("\n".join(reasons(lang)))
    page.until("why, in the phone's language", f"{MESSAGE} && el('toastText').textContent === {said}")
    assert page.js("getComputedStyle(el('toastText')).whiteSpace") == "pre-line", "each reason begins a line"
    page.until("Start is free", "!isStarting && !el('startNext').disabled")
    page.until("it has come", "getComputedStyle(el('toast')).opacity === '1'")
    phone.picture("r1-why-not")
    assert not page.js("window.ERRORS.length"), page.js("ERRORS")
    print(f"{lang}: why a song does not load", flush=True)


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
            check(Stage(page, Check(args), lang, args.pictures), lang)
        except Exception:
            page.picture(os.path.join(args.pictures, f"failed-reason-{lang}.png"))
            print("said:", page.js("el('toastText').textContent"), "errors:", page.js("window.ERRORS"), file=sys.stderr)
            raise
        finally:
            page.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
