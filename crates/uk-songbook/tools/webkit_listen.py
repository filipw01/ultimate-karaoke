#!/usr/bin/env python3
"""Listening to a song in WebKit, the engine of an iPhone's browser, though not with an iPhone's media player.

    webkit_listen.py <address of a private songbook> <folder for the picture>

Needs a display and a sound server that are nobody's (tools/own-sound.sh, apps/desktop/tools/nested.sh), WebKitWebDriver
and WebKitGTK's MiniBrowser. Clicks are real ones: WebKit plays nothing without. Exit code 2: no such browser here.
"""
import base64
import json
import os
import socket
import subprocess
import sys
import time
from urllib.error import HTTPError
from urllib.request import Request, urlopen

BROWSER = "/usr/libexec/webkit2gtk-4.1/MiniBrowser"
DRIVER = "/usr/bin/WebKitWebDriver"


class Page:
    def __init__(self, port):
        self.base = f"http://127.0.0.1:{port}/session"
        options = {"binary": BROWSER, "args": ["--automation"]}
        wanted = {"capabilities": {"alwaysMatch": {"webkitgtk:browserOptions": options}}}
        self.base += "/" + self.ask("POST", "", wanted)["sessionId"]

    def ask(self, method, path, body=None):
        data = json.dumps(body).encode() if body is not None else None
        try:
            with urlopen(Request(self.base + path, data, {"Content-Type": "application/json"}, method=method), timeout=60) as answer:
                return json.loads(answer.read())["value"]
        except HTTPError as error:
            raise AssertionError(f"{path}: {error.read()!r}") from error

    def js(self, expression):
        return self.ask("POST", "/execute/sync", {"script": f"return {expression}", "args": []})

    def until(self, what, expression, seconds=20):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if self.js(expression):
                return
            time.sleep(0.1)
        state = self.js("[listening.currentTime, listening.duration, listening.readyState, listening.error?.message]")
        raise AssertionError(f"waited in vain until {what}: {state}")

    def click(self, selector):
        found = self.ask("POST", "/element", {"using": "css selector", "value": selector})
        self.ask("POST", f"/element/{next(iter(found.values()))}/click", {})


def main():
    base, pictures = sys.argv[1].rstrip("/"), sys.argv[2]
    if not (os.path.exists(BROWSER) and os.path.exists(DRIVER)):
        return 2
    if not os.getenv("UK_OWN_SOUND"):
        sys.exit("run this under tools/own-sound.sh")
    with socket.socket() as free:
        free.bind(("127.0.0.1", 0))
        port = free.getsockname()[1]
    driver = subprocess.Popen([DRIVER, f"--port={port}"])
    page = None
    try:
        time.sleep(1)
        page = Page(port)
        page.ask("POST", "/url", {"url": base + "/"})
        page.until("the join view", "document.querySelector('#joinView')?.checkVisibility() ?? false")
        page.js("(document.querySelector('#joinName').value = 'Ada')")
        page.click("#joinSend")
        page.until("the songs", "document.querySelectorAll('#songs .song').length > 0")
        page.click("#songs .song")
        page.click("#listen")
        page.until("it plays, with its length", "!listening.paused && listening.currentTime > 0.5 && listening.duration > 30")
        page.js("(() => { const seek = el('listenSeek'); seek.value = listening.duration * 0.7;"
                " seek.dispatchEvent(new Event('input')); seek.dispatchEvent(new Event('change')); })()")
        page.until("it plays on from there", "!listening.seeking && listening.currentTime > listening.duration * 0.7 + 0.3")
        if page.js("!el('chorus').hidden"):
            page.click("#chorus")
            page.until("the chorus", "!listening.seeking && Math.abs(listening.currentTime - chorusSec) < 4")
        with open(os.path.join(pictures, "p3-listen-webkit.png"), "wb") as file:
            file.write(base64.b64decode(page.ask("GET", "/screenshot")))
        page.click("#songClose")
        page.until("silence with the sheet closed", "listening.paused && !listening.hasAttribute('src')")
        print("WebKit: played, jumped, stopped;", page.js("navigator.userAgent"))
        return 0
    finally:
        if page:
            page.ask("DELETE", "")
        driver.terminate()
        driver.wait()


if __name__ == "__main__":
    sys.exit(main())
