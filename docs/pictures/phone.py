#!/usr/bin/env python3
"""The README's pictures of a phone, from the running app: docs/pictures/phone.py <program> <empty work folder>

The app runs on a screen nobody sees (tools/nested.sh), with data of its own, on port 4812, with invented songs, covers and four
microphones that hear nothing; a browser is the phone. Run it inside tools/own-sound.sh. Needs a Chromium, as make.ts does. It
leaves phone.png and phone-rating.png in the work folder: look at them, then copy them here."""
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
ORDERS = [("Two Umbrellas", ["Ania", "Tomek"]), ("Paper Moon Motel", ["Ania", "Kuba"]), ("Ostatni tramwaj", ["Ola"]), ("Copper Sky", ["Tomek"]),
          ("Seven Bicycles", ["Ola", "Kuba"]), ("Harbour Lights Again", ["Ania"])]
# Two colours and a drawing for each cover, 100 units wide
COVERS = [("#1d2a6b", "#ff8a5c", '<path d="M8 56a24 24 0 0 1 48 0zM46 70a22 22 0 0 1 44 0z" fill="#ffd9a0"/><path d="M32 56v24M68 70v18" stroke="#ffd9a0" stroke-width="3"/>'),
          ("#06343f", "#1fa3a0", '<g fill="#fff3c4"><circle cx="20" cy="40" r="5"/><circle cx="50" cy="32" r="7"/><circle cx="80" cy="42" r="5"/></g><path d="M0 66q12-8 25 0t25 0 25 0 25 0V100H0z" fill="#04222b"/>'),
          ("#7a2a12", "#f7a63c", '<circle cx="50" cy="56" r="24" fill="#ffe0a3"/><path d="M0 62h100M0 71h100M0 80h100" stroke="#7a2a12" stroke-width="5"/>'),
          ("#0c3b24", "#3fbf6a", '<rect x="36" y="14" width="28" height="72" rx="12" fill="#07231a"/><circle cx="50" cy="30" r="8" fill="#1d4a36"/><circle cx="50" cy="50" r="8" fill="#1d4a36"/><circle cx="50" cy="70" r="9" fill="#b8ffc4"/>'),
          ("#5c0f22", "#e2425a", '<path d="M12 60h76M12 84h76M18 60v24M32 60v24M46 60v24M60 60v24M74 60v24M84 60v24" stroke="#ffd2c9" stroke-width="4"/><rect x="36" y="16" width="28" height="36" fill="#3a0814"/>'),
          ("#2a1250", "#8f5be8", '<path d="M62 18a30 30 0 1 0 18 44a26 26 0 0 1-18-44z" fill="#ffeec2"/><path d="M0 88h100" stroke="#ffeec2" stroke-width="4"/>'),
          ("#2b3a55", "#9fb6d8", '<g fill="#fff6dc"><rect x="22" y="60" width="16" height="22"/><rect x="42" y="60" width="16" height="22"/><rect x="62" y="60" width="16" height="22"/><rect x="42" y="20" width="16" height="22" fill="#ffc861"/></g>'),
          ("#0d3d63", "#4fc3f0", '<g fill="none" stroke="#fff" stroke-width="4"><circle cx="30" cy="62" r="17"/><circle cx="70" cy="62" r="17"/><path d="M30 62l14-26h20l6 26M44 36l8 26"/></g>'),
          ("#3b2208", "#d99a2b", '<rect x="16" y="28" width="68" height="44" rx="8" fill="#fff0c9"/><path d="M22 38h16v14H22zM42 38h16v14H42zM62 38h16v14H62z" fill="#3b2208"/><circle cx="32" cy="74" r="6" fill="#1d1003"/><circle cx="68" cy="74" r="6" fill="#1d1003"/>')]
MICS = [("Blue", "blue"), ("Red", "red"), ("Green", "green"), ("Gold", "yellow")]
for i, (artist, title) in enumerate(SONGS):
    folder = work / "songs" / f"{artist} - {title}"
    folder.mkdir(parents=True)
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "sine=220:duration=24", folder / "song.mp3"], check=True)
    (folder / "song.txt").write_text(f"#ARTIST:{artist}\n#TITLE:{title}\n#LANGUAGE:{'Polish' if i in (3, 6, 8) else 'English'}\n#YEAR:{1979 + 4 * i}\n#COVER:cover.png\n"
                                     "#MP3:song.mp3\n#BPM:240\n#GAP:100\n: 0 4 5 One \n: 6 4 7 two\nE\n", encoding="utf-8")
settings = work / "data/settings"
settings.mkdir(parents=True)
(settings / "songbook.json").write_text('{"port":4812,"autoStart":true,"pinEnabled":false}')
output = {"mpvDeviceId": "auto", "deviceChannels": 2, "channelOffset": 0, "gain": 0}
(settings / "outputs.json").write_text(json.dumps({"game": output, "preview": output, "latencyMs": {}}))
# Each microphone hears an output that nobody plays to. For the app it is one of ALSA's, with a name of its own; it stays awake
# while something records it.
alsa, listeners = "", []
for i, _ in enumerate(MICS, 1):
    subprocess.run(["pactl", "load-module", "module-null-sink", f"sink_name=picture{i}", "rate=48000", "channels=2"], check=True, stdout=subprocess.DEVNULL)
    subprocess.run(["pactl", "load-module", "module-remap-source", f"master=picture{i}.monitor", f"source_name=picture_mic{i}"], check=True, stdout=subprocess.DEVNULL)
    alsa += f'pcm.picture_mic{i} {{\n type pipewire\n playback_node "-1"\n capture_node "picture_mic{i}"\n hint {{ show on description "picture_mic{i}" }}\n}}\n'
    listeners.append(subprocess.Popen(["parec", f"--device=picture_mic{i}"], stdout=subprocess.DEVNULL))
(work / "alsa.conf").write_text(alsa)
os.environ["ALSA_CONFIG_PATH"] = f"/usr/share/alsa/alsa.conf:{work / 'alsa.conf'}"
(settings / "players.json").write_text(json.dumps({"players": [
    {"id": i, "active": True, "micName": name, "color": color, "mixMuted": True, "mic": {"deviceId": f"picture_mic{i}", "channel": "Mono"}}
    for i, (name, color) in enumerate(MICS, 1)]}))

with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
    page = sofa.Browser(sofa.browser(), profile)
    page.open_page()
    page.send("Emulation.setDeviceMetricsOverride", {"width": 600, "height": 600, "deviceScaleFactor": 1, "mobile": False})
    for (artist, title), (dark, light, drawing) in zip(SONGS, COVERS):
        svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="600" height="600"><linearGradient id="g" x2="1" y2="1"><stop stop-color="{light}"/>'
               f'<stop offset="1" stop-color="{dark}"/></linearGradient><rect width="100" height="100" fill="url(#g)"/>{drawing}</svg>')
        page.js(f"document.body.style.margin = 0, void (document.body.innerHTML = {json.dumps(svg)})")
        page.picture(work / "songs" / f"{artist} - {title}" / "cover.png")
    page.close()

base = "http://127.0.0.1:4812"
with open(work / "app.log", "wb") as log:
    tv = subprocess.Popen(["timeout", "180", root / "apps/desktop/tools/nested.sh", app, "--data-dir", work / "data", "--songs", work / "songs",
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

        def picture(name):
            page.js("void document.activeElement?.blur(), scrollTo(0, 0), hideToast()")
            time.sleep(1.2)
            page.picture(work / "large.png")
            # 256 colours: a third of the size
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", work / "large.png", "-vf", "split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=sierra2_4a",
                            work / f"{name}.png"], check=True)

        sofa.stage(page, "next")
        picture("phone")
        sofa.tap(page, "#startNext")
        page.until("it runs", "refreshControls().then(() => stageKind() === 'singing')", 20)
        sofa.tap(page, "nav.tabs button[data-tab=queueView]")
        page.until("it can be rated", "refreshControls().then(() => stageKind() === 'rate')", 60)
        sofa.settled(page)
        sofa.tap(page, "#rateLiked [data-stars='5']")
        sofa.tap(page, "#rateAccuracy [data-stars='4']")
        picture("phone-rating")
        page.close()
finally:
    tv.terminate()
    tv.wait()
    for listener in listeners:
        listener.terminate()
