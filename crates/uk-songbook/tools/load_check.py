#!/usr/bin/env python3
"""How long a phone takes from opening the address until its songs can be searched: a slow Wi-Fi, a slow processor.

    load_check.py <address of a private songbook> [--mbit 5] [--delay 100] [--phones 1] [--cpu 4] [--language en] [--list] [--limits 1000,500]
                  [--most 4,65000]

Each phone is a browser with an empty cache, that loads the page once without a name (the join view), joins, forgets its cache,
loads it as a known guest ("first") and once more with its cache ("second"). All phones share one Wi-Fi: a proxy here lets
through --mbit in all, and delays each way by half of --delay, also for opening a connection, with TCP's slow start. What it does
not have: lost packets. --list: every request of the first phone, with the time the server itself needed. --limits: the most
milliseconds for the first and the second load. --most: the most requests and bytes until the songs and their numbers
are there. --language: the phone's own, whose words come inside the page. Exit code 2: no browser here.
"""
import sys
sys.dont_write_bytecode = True
from sofa_check import Browser, browser

import argparse
import asyncio
import json
import os
import tempfile
import threading
import time
from urllib.parse import urlsplit

READY = "typeof library !== 'undefined' && library !== null && document.querySelectorAll('#songs .song').length > 0"
# Asked for in the same step that draws the list, or after it: nothing of it may come sooner
AFTER_LIST = ("/fonts/", "/api/controls")
JOIN = "document.querySelector('#joinView')?.checkVisibility() && typeof state !== 'undefined' && !!state"


class Wifi:
    """A TCP proxy with one shared, slow line. Remembers when each connection's bytes passed the server's side."""

    def __init__(self, port, mbit, delay_ms):
        self.target, self.bytes_per_sec, self.one_way = port, mbit * 1e6 / 8, delay_ms / 2000
        self.free_at = {"up": 0.0, "down": 0.0}
        self.served, self.open = [], set()
        self.loop = asyncio.new_event_loop()
        ready = threading.Event()

        def run():
            asyncio.set_event_loop(self.loop)
            server = self.loop.run_until_complete(asyncio.start_server(self.phone, "127.0.0.1", 0))
            self.port = server.sockets[0].getsockname()[1]
            ready.set()
            self.loop.run_forever()

        threading.Thread(target=run, daemon=True).start()
        ready.wait()

    def cut(self):
        """Every phone opens a new connection for what it asks next, as after a while in a pocket."""
        for connection in list(self.open):
            self.loop.call_soon_threadsafe(connection.close)
        time.sleep(0.2)

    async def phone(self, from_phone, to_phone):
        self.open.add(to_phone)
        # SYN and its answer
        await asyncio.sleep(2 * self.one_way)
        from_server, to_server = await asyncio.open_connection("127.0.0.1", self.target)
        asked = []
        await asyncio.gather(self.pipe(from_phone, to_server, "up", asked), self.pipe(from_server, to_phone, "down", asked))

    async def pipe(self, reader, writer, way, asked):
        queue = asyncio.Queue()
        # TCP's slow start: ten packets in the first round trip, then twice as many in each.
        window, sent, round_at = 14600, 0, 0.0

        async def deliver():
            while (item := await queue.get()) is not None:
                at, data = item
                await asyncio.sleep(max(0, at - time.monotonic()))
                try:
                    if way == "up" and data.split(b" ", 1)[0] in (b"GET", b"POST", b"HEAD"):
                        asked.append((time.monotonic(), data.split(b" ", 2)[1].decode()))
                    writer.write(data)
                    await writer.drain()
                except ConnectionError:
                    pass
            writer.close()

        delivery = asyncio.ensure_future(deliver())
        try:
            while data := await reader.read(1460 * 4):
                now = time.monotonic()
                if way == "down" and data.startswith(b"HTTP/1.1") and asked:
                    since, path = asked.pop(0)
                    self.served.append((path, (now - since) * 1000))
                if now > round_at + 2 * self.one_way:
                    round_at, sent = now, 0
                elif sent + len(data) > window:
                    round_at, sent, window = round_at + 2 * self.one_way, 0, window * 2
                sent += len(data)
                self.free_at[way] = max(round_at if sent == len(data) else now, now, self.free_at[way]) + len(data) / self.bytes_per_sec
                queue.put_nowait((self.free_at[way] + self.one_way, data))
        except ConnectionError:
            pass
        queue.put_nowait(None)
        await delivery


class Phone:
    def __init__(self, number, base, program, cpu, language):
        self.name, self.base = f"Phone {number} {os.getpid()}", base
        self.folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.page = Browser(program, self.folder.name)
        self.page.open_page()
        self.page.send("Network.enable")
        if language:
            self.page.send("Network.setExtraHTTPHeaders", {"headers": {"Accept-Language": language}})
        self.language = language
        self.page.send("Emulation.setCPUThrottlingRate", {"rate": cpu})
        # The moment the songs, or the join view, are there and drawn, on the page's own clock.
        self.page.send("Page.addScriptToEvaluateOnNewDocument", {"source": f"""
            (() => {{ const seen = () => {{
                if (!window.joinAt && document.body && ({JOIN})) window.joinAt = performance.now();
                if ({READY}) {{ window.songsAt = performance.now(); return; }}
                requestAnimationFrame(seen); }};
              requestAnimationFrame(seen); }})()"""})

    def load(self, until):
        """Milliseconds from opening the address, and the requests up to then."""
        page = self.page
        page.events.clear()
        page.send("Page.navigate", {"url": self.base + "/"})
        page.until(until, f"window.{until} > 0", 60)
        if until == "songsAt":
            page.until("the numbers", "performance.getEntriesByType('resource').some(e => e.name.includes('/api/numbers') && e.responseEnd > 0)", 60)
        took = page.js(f"window.{until}")
        paint = page.js("performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? 0")
        requests = page.js("""[performance.getEntriesByType('navigation')[0], ...performance.getEntriesByType('resource')].map(e =>
            [new URL(e.name).pathname, e.startTime, e.requestStart, e.responseStart, e.responseEnd, e.transferSize, e.decodedBodySize])""")
        # The numbers belong to it, even when the list was drawn before they were asked for. What is
        # asked for once the list is there does not, whichever comes first: that question or the drawing.
        listed = max((r[4] for r in requests if r[0] == "/api/library"), default=0)
        assert not self.language or page.js("document.documentElement.lang") == self.language
        early = [r[0] for r in requests if r[0].startswith(AFTER_LIST) and r[1] < listed]
        assert until != "songsAt" or not early, f"asked for before the songs: {early}"
        return {"ms": took, "paint": paint, "requests": [r for r in requests if (r[1] < took or r[0] == "/api/numbers") and not r[0].startswith(AFTER_LIST)]}

    def run(self, start):
        # A phone's browser is already running when the QR code is read.
        self.page.send("Page.navigate", {"url": self.base + "/favicon.ico"})
        time.sleep(0.5)
        start.wait()
        self.join = self.load("joinAt")
        self.page.js(f"""fetch('/api/singers', {{ method:'POST', headers:{{ 'Content-Type':'application/json' }},
            body:JSON.stringify({{ action:'join', client, name:{json.dumps(self.name)} }}) }}).then(r => {{ if (!r.ok) throw new Error('not joined: ' + r.status); }})""")
        self.page.send("Page.navigate", {"url": "about:blank"})
        self.page.send("Network.clearBrowserCache")
        start.wait()
        self.first = self.load("songsAt")
        self.page.send("Page.navigate", {"url": "about:blank"})
        start.wait()
        self.second = self.load("songsAt")

    def close(self):
        self.page.close()
        self.folder.cleanup()


def show(name, load, wifi):
    print(f"\n{name}: first drawn {load['paint']:.0f} ms, usable {load['ms']:.0f} ms")
    print(f"  {'request':24}{'asked':>7}{'waited':>8}{'loaded':>8}{'bytes':>9}{'unpacked':>10}{'server':>8}")
    for path, asked, sent, first, done, size, unpacked in load["requests"]:
        own = next((ms for p, ms in wifi.served if p.split("?")[0] == path), None)
        print(f"  {path:24}{asked:7.0f}{first - asked:8.0f}{done:8.0f}{size:9.0f}{unpacked:10.0f}"
              + (f"{own:8.1f}" if own is not None else "       –"))
    print(f"  {len(load['requests'])} requests, {sum(r[5] for r in load['requests']):.0f} bytes")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base")
    parser.add_argument("--mbit", type=float, default=5)
    parser.add_argument("--delay", type=float, default=100)
    parser.add_argument("--phones", type=int, default=1)
    parser.add_argument("--cpu", type=float, default=4)
    parser.add_argument("--language")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--limits")
    parser.add_argument("--most")
    args = parser.parse_args()
    address = urlsplit(args.base)
    if address.hostname != "127.0.0.1" or address.port in (None, 4747):
        parser.error("only a private songbook on this computer")
    program = browser()
    if not program:
        return 2
    wifi = Wifi(address.port, args.mbit, args.delay)
    phones = [Phone(i + 1, f"http://127.0.0.1:{wifi.port}", program, args.cpu, args.language) for i in range(args.phones)]
    failed = []
    try:
        start = threading.Barrier(len(phones), action=wifi.cut)

        def run(phone):
            try:
                phone.run(start)
            except Exception as error:
                failed.append(f"{phone.name}: {error!r}")
                start.abort()

        threads = [threading.Thread(target=run, args=(phone,)) for phone in phones]
        [thread.start() for thread in threads]
        [thread.join() for thread in threads]
        if failed:
            sys.exit("\n".join(failed))
        if args.list:
            for name in ("join", "first", "second"):
                show(name, getattr(phones[0], name), wifi)
            print()
        worst = {name: max(getattr(p, name)["ms"] for p in phones) for name in ("join", "first", "second")}
        drawn = {name: max(getattr(p, name)["paint"] for p in phones) for name in worst}
        print(f"{args.phones} phone(s), {args.mbit:g} Mbit/s, {args.delay:g} ms, processor 1/{args.cpu:g}: "
              + ", ".join(f"{name} {worst[name]:.0f} ms (drawn {drawn[name]:.0f})" for name in worst), flush=True)
        if args.most:
            requests, size = map(int, args.most.split(","))
            for name in worst:
                asked = getattr(phones[0], name)["requests"]
                sent = sum(r[5] for r in asked)
                print(f"{name}: {len(asked)} requests, {sent:.0f} bytes")
                assert len(asked) <= requests and sent <= size, [(r[0], r[5]) for r in asked]
        if args.limits:
            first, second = map(float, args.limits.split(","))
            slow = {n: ms for n, ms in worst.items() if ms > (second if n == "second" else first)}
            assert not slow, slow
    finally:
        for phone in phones:
            phone.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
