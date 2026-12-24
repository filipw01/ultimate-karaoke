#!/usr/bin/env python3
"""Why a song could not be made, on a phone, in English and Polish. For the tests' own app (tests/songbook/fake_app.rs), whose
search "why bot" finds a video that fails for this reason.

    making_check.py <address of a private songbook> <folder for the pictures>
"""

import sys
sys.dont_write_bytecode = True
from phone_check import Check, arguments, wait_for
from parts_check import press
from sofa_check import CHOSEN_NAMES, Browser, browser, fits, person, shown, type_into

import json
import os
import re
import tempfile
from pathlib import Path

LANGUAGES = Path(__file__).resolve().parents[3] / "languages"
OF_THE_VIDEO = {"private", "age", "country", "live", "removed", "no_artist"}
WITH_WORDS = {"no_words", "lyrics_service"}


def text(page, selector):
    return page.js(f"document.querySelector({json.dumps(selector)}).textContent")


def order(page, why):
    type_into(page, "#makeQuery", f"why {why}")
    press(page, "#makeFind")
    page.until("a video", shown("#makeOptions"))
    press(page, "#makeStart")


def check_language(page, check, lang, pictures):
    texts = json.loads((LANGUAGES / f"{lang}.json").read_text())
    reasons = [key.removeprefix("sofa.make_why_") for key in texts if key.startswith("sofa.make_why_")]
    page.go(check.base + "/")
    page.js(f"localStorage.clear(); sessionStorage.clear(); localStorage.setItem('sofa_lang', '{lang}')")
    page.go(check.base + "/")
    page.until("the join view", shown("#joinView") + f" && document.documentElement.lang === '{lang}'")
    type_into(page, "#joinName", {"en": "Ania", "pl": "Ola"}[lang])
    press(page, "#joinSend")
    page.until("the songs", shown("#songsView"))
    press(page, "#makeChip")

    def picture(name):
        fits(page, name)
        page.picture(os.path.join(pictures, f"{name}-{lang}.png"))

    for why in [*reasons, "other"]:
        order(page, why)
        page.until(why, shown("#makeProgress[data-step=failed]"))
        said = texts["sofa.make_failed_because"].replace("{0}", "Demucs failed: out of memory") if why == "other" else texts[f"sofa.make_why_{why}"]
        assert text(page, "#makeWhy") == said, (why, text(page, "#makeWhy"))
        assert page.js(shown("#makeAgain")) == (why not in OF_THE_VIDEO), why
        assert page.js(shown("#againWords")) == (why in WITH_WORDS), why
        assert not page.js(shown("#makeStop")), why
        picture(f"why-{why}")
        # The way back to what the search found; the main one where trying again is no use
        assert page.js("el('makeOther').classList.contains('go')") == (why in OF_THE_VIDEO), why
        press(page, "#makeOther")
        page.until("the search again", shown("#makeForm") + " && " + shown("#makeStart"))

    # A search that is refused says the same
    type_into(page, "#makeQuery", "why search bot")
    press(page, "#makeFind")
    page.until("the refusal", f"el('makeError').textContent === {json.dumps(texts['sofa.make_why_bot'])}")
    assert not text(page, "#makeWhy"), "the last failure is gone"
    picture("search-refused")

    # Without words nothing is asked again; with them it goes on, with the same video
    order(page, "no_words")
    page.until("no words", shown("#againWords"))
    press(page, "#makeAgain")
    assert page.js("document.activeElement.id") == "againWords"
    type_into(page, "#againWords", "La la la")
    press(page, "#makeAgain")
    page.until("it goes on", shown("#makeStop") + " && document.querySelectorAll('#makeProgress .ev-stp').length === 5")
    assert not page.js(shown("#makeAgain")) and not text(page, "#makeWhy")
    press(page, "#makeStop")
    page.until("stopped", shown("#makeProgress[data-step=stopped]"))

    # Everybody is chosen, and can be changed before it is ordered and while it is made
    me = page.js("state.me")
    who = lambda: (press(page, "#makeWho"), page.until("who sings", shown("#whoSheet")))
    for name in ("Bea", "Cyd"):
        check.api("singers", action="add", name=name)
    page.until("the singers", "refresh().then(() => state.singers.length === 3)")
    press(page, "#makeClose")
    press(page, "#makeChip")
    type_into(page, "#makeQuery", "why waiting")
    press(page, "#makeFind")
    page.until("a video", shown("#makeWho"))
    who()
    assert page.js(CHOSEN_NAMES) == [me, "Bea", "Cyd"], page.js(CHOSEN_NAMES)
    press(page, person("Bea") + " .pick")
    picture("who-sings-new")
    press(page, "#whoClose")
    press(page, "#makeStart")
    page.until("it waits", shown("#makeProgress[data-step=waiting]"))
    saved = lambda: [one["name"] for one in check.api("make", action="status", id="one")["singers"]]
    assert saved() == [me, "Cyd"], saved()
    # Now each choice is kept at once; nobody is not an answer
    who()
    assert page.js(CHOSEN_NAMES) == [me, "Cyd"]
    press(page, person("Cyd") + " .pick")
    wait_for("the choice kept", lambda: saved() == [me])
    page.js("checkJob()")
    page.until("the choice outlives a look at the job", f"!makingRequest && {CHOSEN_NAMES}.length === 1")
    press(page, person(me) + " .pick")
    page.until("somebody has to sing", "el('whoError').textContent === t('sofa.queue_singers')")
    assert saved() == [me] == page.js(CHOSEN_NAMES), saved()
    press(page, person("Bea") + " .pick")
    press(page, person(me) + " .pick")
    wait_for("Bea alone", lambda: saved() == ["Bea"])
    assert not page.js("el('whoError').textContent")
    picture("who-sings-made")
    press(page, "#whoClose")
    for name in ("Bea", "Cyd"):
        check.api("singers", action="remove", name=name)
    said = re.escape(texts["sofa.make_waiting"]).replace(re.escape("{0}"), r"\d\d:\d\d( [AP]M)?")
    assert re.fullmatch(said, text(page, "#makeWhy")), text(page, "#makeWhy")
    assert page.js(shown("#makeStop")) and not page.js(shown("#makeForm"))
    picture("waiting")
    # Still so after the page was closed and opened, on the page it was left on
    page.go(check.base + "/")
    page.until("it waits", shown("#makeProgress[data-step=waiting]") + " && " + shown("#makeStop"))
    press(page, "#makeStop")
    page.until("stopped", shown("#makeProgress[data-step=stopped]") + " && " + shown("#makeForm"))
    check.api("singers", action="remove", name=me)
    print(f"{lang}: {len(reasons) + 1} reasons, the waiting and another try work", flush=True)


def main():
    args = arguments(pictures=True)
    check = Check(args)
    program = browser()
    if not program:
        print("no headless browser here: set SOFA_BROWSER", file=sys.stderr)
        return 2
    os.makedirs(args.pictures, exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        page = Browser(program, profile)
        try:
            page.open_page()
            for lang in [args.language] if args.language else ("en", "pl"):
                check_language(page, check, lang, args.pictures)
        except Exception:
            page.picture(os.path.join(args.pictures, "failed.png"))
            raise
        finally:
            page.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
