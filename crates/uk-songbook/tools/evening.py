"""Drive only the isolated cargo test party. No engine, sound, or external network."""
import json
import sys
import tempfile
from urllib.parse import urlsplit
from urllib.request import Request, urlopen

from sofa_check import Browser, browser, shown


def evening(base, page):
    def api(path, **body):
        data = json.dumps(body).encode() if body else None
        request = Request(base + "/api/" + path, data, {"Content-Type": "application/json"})
        with urlopen(request, timeout=5) as response:
            return json.loads(response.read() or b"null")

    names = ["Anna", "Bob", "Ola", "Jan"]
    for index, name in enumerate(names):
        if index < 2:
            api("singers", action="join", client=f"telephone{index}", name=name)
        else:
            api("singers", action="add", name=name)
        api("mics", action="take", mic=index+1, name=name)
    state = api("state")
    assert [s["hasPhone"] for s in state["singers"]] == [True, True, False, False]
    labels = {m["mic"]: m["name"] for m in state["mics"] if m["usable"]}
    assert len(set(labels.values())) == 4 and all(labels.values())
    duet = [{"name": "Anna", "voice": 0}, {"name": "Bob", "voice": 1}]
    api("queue", action="add", songId="duet", singers=duet, client="telephone0")
    api("queue", action="add", songId="queen", singers=[{"name": n} for n in names[2:]], client="telephone1")
    assert api("controls")["singers"]["duet"] == duet
    video = api("make", action="search", query="Home Song")[0]
    job = api("make", action="start", source=video["source"], client="telephone1")
    assert api("make", action="status", id=job["id"])["step"] == "queued"
    assert api("controls")["singers"]["made"] == [{"name": "Bob"}]

    if page:
        page.go(base + "/sofa")
        page.js("localStorage.setItem('sofa_client','telephone0');sessionStorage.setItem('sofa_tab','queueView')")
        page.go(base + "/sofa")
        page.until("queue", shown("#queueView"))

    for entry, expected in [("duet", {"Anna": "Blue", "Bob": "Red"}),
                            ("queen", {"Ola": "Blue", "Jan": "Gold"}), ("made", {"Bob": "Red"})]:
        api("control", action="load-queue", songId=entry)
        plan = api("state")["next"]["takes"]
        assert {take["name"]: labels[take["mic"]] for take in plan} == expected, plan
        api("control", action="play")
        running = api("controls")
        assert running["playback"] == "playing" and running["tvControlsVisible"] is False
        assert api("state")["next"] is None
        if page:
            page.js("refreshControls()")
            assert page.js("controls.playback === 'playing' && document.querySelector('#nowCard').checkVisibility()")
            assert not page.js("""[...document.querySelectorAll('#nowCard :is(button,input,select,a,[role=button]),#startNext')]
                                .some(node => node.checkVisibility())""")
        if entry == "duet":
            api("mics", action="pass", mic=1, to={"name": "Ola"})
            assert api("state")["mics"][0]["holder"] == "Ola"
        api("control", action="skip-song")
    assert not api("controls")["queue"]
    assert api("tonight")["songs"]


if __name__ == "__main__":
    address = urlsplit(sys.argv[1])
    if address.hostname != "127.0.0.1" or address.port in (None, 8001, 4747):
        raise ValueError("Use the temporary test server")
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        phone = Browser(browser(), profile) if browser() else None
        try:
            if phone:
                phone.open_page()
            evening(sys.argv[1], phone)
        finally:
            if phone:
                phone.close()
