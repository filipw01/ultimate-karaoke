#!/usr/bin/env python3
"""The README's picture of a phone, from the running app: docs/pictures/phone.py <program> <empty work folder>

The app runs on a screen nobody sees (tools/nested.sh), with data of its own, on port 4812, with invented songs; a browser is the
phone. Run it inside tools/own-sound.sh. Needs a Chromium, as make.ts does."""
import colorsys
import glob
import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "crates/uk-songbook/tools"))
sys.dont_write_bytecode = True
import sofa_check as sofa  # noqa: E402

assert os.environ.get("UK_OWN_SOUND"), "run it inside tools/own-sound.sh"
app, work = sys.argv[1], Path(sys.argv[2]).resolve()
SONGS = [("Mara Quill & Joe Tandy", "Two Umbrellas"), ("Stary Port", "Harbour Lights Again"), ("Glass Orchard", "Copper Sky"),
         ("Poranny Autobus", "Zielone światło"), ("Saint Avenue", "Red Balcony"), ("The Late Trams", "Paper Moon Motel"),
         ("Kwartet Żółć", "Kołysanka z trzeciego piętra"), ("Nora Fields", "Seven Bicycles"), ("Poranny Autobus", "Ostatni tramwaj")]
ORDERS = [("Two Umbrellas", ["Ania", "Tomek"]), ("Ostatni tramwaj", ["Ola"]), ("Paper Moon Motel", ["Ania", "Kuba"]), ("Copper Sky", ["Tomek"])]
color = lambda hue: "0x%02x%02x%02x" % tuple(int(255 * part) for part in colorsys.hsv_to_rgb(hue % 1, .75, .95))
for i, (artist, title) in enumerate(SONGS):
    folder = work / "songs" / f"{artist} - {title}"
    folder.mkdir(parents=True)
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"gradients=size=600x600:nb_colors=2:c0={color(i * .27)}:c1={color(i * .27 + .15)}:x0=0:y0=0:x1=600:y1=600",
                    "-frames:v", "1", folder / "cover.jpg"], check=True)
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "sine=220:duration=40", folder / "song.mp3"], check=True)
    (folder / "song.txt").write_text(f"#ARTIST:{artist}\n#TITLE:{title}\n#LANGUAGE:{'Polish' if i in (3, 6, 8) else 'English'}\n#YEAR:{1979 + 4 * i}\n#COVER:cover.jpg\n"
                                     "#MP3:song.mp3\n#BPM:240\n#GAP:100\n: 0 4 5 One \n: 6 4 7 two\nE\n", encoding="utf-8")
settings = work / "data/settings"
settings.mkdir(parents=True)
(settings / "songbook.json").write_text('{"port":4812,"autoStart":true,"pinEnabled":false}')
output = {"mpvDeviceId": "auto", "deviceChannels": 2, "channelOffset": 0, "gain": 0}
(settings / "outputs.json").write_text(json.dumps({"game": output, "preview": output, "latencyMs": {}}))

base = "http://127.0.0.1:4812"
with open(work / "app.log", "wb") as log:
    tv = subprocess.Popen(["timeout", "120", root / "apps/desktop/tools/nested.sh", app, "--data-dir", work / "data", "--songs", work / "songs",
                           "--engine-folder", "/nowhere", "--usdb-url", "http://127.0.0.1:9"], stdout=log, stderr=log)
page = None
try:
    for _ in range(300):
        try:
            urllib.request.urlopen(base, timeout=1).close()
            break
        except OSError:
            time.sleep(.1)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        page = sofa.Browser(sofa.browser(), profile)
        page.open_page()
        page.go(base + "/")
        page.js("localStorage.setItem('sofa_lang', 'en')")
        page.go(base + "/")
        page.until("the join view", sofa.shown("#joinView"))
        sofa.type_into(page, "#joinName", "Ania")
        sofa.tap(page, "#joinSend")
        page.until("the songs", sofa.shown("#songs .song"), 30)
        sofa.tap(page, "nav.tabs button[data-tab=homeView]")
        # Its rows come with the scores
        page.until("tonight", sofa.shown("#peopleOpen"))
        sofa.tap(page, "#peopleOpen")
        page.until("the people", sofa.shown("#peopleView"))
        for name in ("Tomek", "Ola", "Kuba"):
            sofa.tap(page, "#addSinger")
            sofa.type_into(page, "#sheetName", name)
            sofa.tap(page, "#sheetSave")
            page.until(f"{name} is there", sofa.shown(f'#singers [data-singer="{name}"]') + " && !" + sofa.shown("#sheet"))
        sofa.tap(page, "nav.tabs button[data-tab=songsView]")
        for title, singers in ORDERS:
            sofa.pick_song(page, page.js(f"library.find(row => row[1] === {json.dumps(title)})"))
            sofa.open_who(page)
            # First those who sing, as one always has to be chosen
            for wanted in (True, False):
                for name in ("Ania", "Tomek", "Ola", "Kuba"):
                    if (name in singers) == wanted and page.js(f"chosen.some(one => one.name === '{name}')") != wanted:
                        sofa.tap(page, sofa.person(name) + " .pick")
            sofa.tap(page, "#whoClose")
            sofa.tap(page, "#singLater")
            page.until("it is ordered", "!" + sofa.shown("#songSheet"))
        sofa.type_into(page, "#search", "")
        page.js("el('search').blur(); hideToast()")
        for tab in page.js("Array.from(document.querySelectorAll('nav.tabs button'), one => one.dataset.tab)"):
            sofa.tap(page, f"nav.tabs button[data-tab={tab}]")
            time.sleep(1)
            page.picture(work / f"{tab}.png")
        page.close()
finally:
    tv.terminate()
    tv.wait()
