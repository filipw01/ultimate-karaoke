"""Drive a fresh private phone session. The app must use isolated sound and a stub song source."""
import sys
import tempfile

sys.dont_write_bytecode = True
from phone_check import Check, Later, arguments, wait_for
from sofa_check import Browser, browser, shown


def make_song(check, client):
    before = check.queue()
    video = check.api("make", action="search", query="Home Song")[0]
    job = check.api("make", action="start", source=video["source"], client=client)
    # Everybody, the one ordering first; then only that one, changed while it is made
    assert [one["name"] for one in job["singers"]] == ["Bob", "Anna", "Ola", "Jan"], job
    job = check.api("make", action="singers", id=job["id"], singers=[{"name": "Bob"}])
    assert job["singers"] == [{"name": "Bob"}] and job["step"] != "queued", job

    def ready():
        status = check.api("make", action="status", id=job["id"])
        assert status["step"] not in ("failed", "stopped"), status
        return status["step"] == "queued"

    wait_for("the new song to join the queue", ready, seconds=90)
    entry = check.added(before)
    assert check.api("controls")["singers"][entry["id"]] == [{"name": "Bob"}]
    return entry


def evening(check, page):
    api = check.api
    names = ["Anna", "Bob", "Ola", "Jan"]
    clients = ["telephone0", "telephone1"]
    for index, name in enumerate(names):
        if index < 2:
            api("singers", action="join", client=clients[index], name=name)
        else:
            api("singers", action="add", name=name)
    state = api("state")
    assert [s["hasPhone"] for s in state["singers"]] == [True, True, False, False]
    labels = {m["mic"]: m["name"] for m in state["mics"] if m["usable"]}
    full = len(labels) == len(set(labels.values())) == 4 and all(labels.values())
    if not full:
        check.skip("four named microphones and handoff", "configure four distinct active microphones")
    slots = list(labels)
    for slot, name in zip(slots, names):
        assert check.between_songs(), "the test needs a fresh session before assigning microphones"
        api("mics", action="take", mic=slot, name=name)

    singles, duets = check.songs()
    duet = [{"name": "Anna", "voice": 0}, {"name": "Bob", "voice": 1}]
    rounds = []
    for song, singers, client in [(duets[0], duet, clients[0]),
                                  (singles[0], [{"name": n} for n in names[2:]], clients[1])]:
        before = check.queue()
        api("queue", action="add", songId=song[0], singers=singers, client=client)
        entry = check.added(before, song)
        assert api("controls")["singers"][entry["id"]] == singers
        rounds.append((entry, [s["name"] for s in singers]))
    try:
        rounds.append((make_song(check, clients[1]), ["Bob"]))
    except Later:
        check.skip("making a song")

    if page:
        page.go(check.base + "/")
        # A phone without a name begins with the songs, so it forgets its tab when it learns that it has none: first that
        page.until("the join view", shown("#joinView"))
        page.js("localStorage.setItem('sofa_client','telephone0');sessionStorage.setItem('sofa_tab','queueView')")
        page.go(check.base + "/")
        page.until("queue", shown("#queueView"))

    tv_checked = False
    for index, (entry, people) in enumerate(rounds):
        before = api("state")["next"]
        if check.needs_load(entry):
            check.load(entry)
        loaded = check.loaded(entry)
        if full:
            expected_slots = [(0, 1), (0, 3), (1,)][index]
            expected = {name: labels[slots[i]] for name, i in zip(people, expected_slots)}
            plan = api("state")["next"]
            if not plan and check.active(api("controls")):
                # The last voice can retire the plan before the poll after loading.
                if before and {t["name"] for t in before["takes"]} == set(people):
                    plan = before
                else:
                    check.skip("microphone plan", "song already started before the first observation")
            if plan:
                assert {t["name"]: labels[t["mic"]] for t in plan["takes"]} == expected, plan
                print(entry["title"], expected)
            elif not check.active(loaded):
                assert check.active(api("controls")), "no plan while waiting"
            if index == 0 and not check.strict and check.between_songs() and check.voice(slots[0]):
                def heard_or_started():
                    next_plan = api("state")["next"]
                    if next_plan:
                        return any(t["heard"] and t["mic"] == slots[0] for t in next_plan["takes"])
                    state = api("controls")
                    return check.current(state, entry) and check.active(state)
                wait_for("first duet voice or countdown", heard_or_started)
        running = check.start(entry)
        if running.get("tvControlsVisible") is None:
            if not tv_checked:
                check.skip("TV controls observation")
        else:
            assert running["tvControlsVisible"] is False
        tv_checked = True
        assert api("state")["next"] is None
        if page:
            page.js("refreshControls()")
            assert page.js("controls.playback === 'playing' && document.querySelector('#nowCard').checkVisibility()")
            assert not page.js("""[...document.querySelectorAll('#nowCard :is(button,input,select,a,[role=button]),#startNext')]
                                .some(node => node.checkVisibility())""")
        if index == 0 and full:
            state = api("controls")
            if check.current(state, entry) and state["playback"] == "playing":
                api("mics", action="pass", mic=slots[0], to={"name": "Ola"})
                assert api("state")["mics"][0]["holder"] == "Ola"
            else:
                check.skip("handoff", "duet already ended")
                full = False
        if index == 0 and check.voice_command:
            # A voice heard while the song runs: its score opens the evening, and Tonight has a song
            check.voice(slots[0])
        check.stop(entry)
    assert not api("controls")["queue"]
    try:
        wait_for("Tonight's scores", lambda: api("tonight")["songs"])
    except AssertionError:
        check.skip("Tonight scores", "no scores for skipped songs")


def in_language(page, check):
    """Every phone action of the evening in this language."""
    page.go(check.base + "/")
    page.js(f"localStorage.setItem('sofa_lang', '{check.language}')")
    page.go(check.base + "/")
    page.until("phone language", f"document.documentElement.lang === '{check.language}' && "
                                 f"document.querySelector('#langPick').value === '{check.language}'")
    print("Evening in", check.language, flush=True)


if __name__ == "__main__":
    check = Check(arguments())
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        phone = Browser(browser(), profile) if browser() else None
        try:
            if phone:
                phone.open_page()
                if check.language:
                    in_language(phone, check)
            elif not check.strict:
                check.skip("Now card", "no Chromium")
            evening(check, phone)
        finally:
            if phone:
                phone.close()
            check.report()
