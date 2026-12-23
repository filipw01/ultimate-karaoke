#!/usr/bin/env python3
"""The parts of the phone page around a song, used the way a guest uses them, in a real browser on a phone's screen.

    parts_check.py <address of a songbook, e.g. http://127.0.0.1:5055> <folder for the pictures>

Search, sorting, "Surprise me", listening, the words, many songs from one phone, the music between songs, rating, closing
the scores, the next song from the result and the end of the evening: once in English, once in Polish. Every tap is a real
one at the button's place, so a button that is covered or off the screen fails. Works against the test's own app and the real one
(a private session, see phone_check.py). With SOFA_SPEED set it only measures how quick the list of songs is on a slow phone.
"""

import sys
sys.dont_write_bytecode = True
from phone_check import Check, arguments, wait_for
from sofa_check import Browser, browser, end_of_the_queue_first, fits, pick_song, shown, type_into

import json
import os
import shlex
import subprocess
import tempfile
import threading

PHONES = {"en": "Ania", "pl": "Ola"}
MANY = 12


def place(page, selector, x=0.5):
    """The middle of an element (or `x` of its width), after scrolling it into view; nothing may lie over it."""
    found = page.js(f"""(() => {{
        const wanted = document.querySelector({json.dumps(selector)});
        if (!wanted || !wanted.checkVisibility()) return 'not shown';
        if (wanted.disabled) return 'disabled';
        wanted.scrollIntoView({{ block:'center', behavior:'instant' }});
        const box = wanted.getBoundingClientRect();
        const at = {{ x:box.left + box.width * {x}, y:box.top + box.height / 2 }};
        const top = document.elementFromPoint(at.x, at.y);
        return wanted.contains(top) ? at : 'covered by ' + (top?.id || top?.className || top?.tagName);
    }})()""")
    assert isinstance(found, dict), f"{selector}: {found}"
    return found


def mouse(page, kind, at):
    page.send("Input.dispatchMouseEvent", {"type": kind, "x": at["x"], "y": at["y"], "button": "left",
                                           "buttons": 0 if kind == "mouseReleased" else 1, "clickCount": 1})


def press(page, selector):
    page.until(selector + " to be there", shown(selector))
    at = place(page, selector)
    mouse(page, "mousePressed", at)
    mouse(page, "mouseReleased", at)


def tab(page, view):
    press(page, f"nav.tabs button[data-tab={view}]")
    page.until(view, shown("#" + view))


def choose(page, selector, value):
    page.js(f"(() => {{ const el = document.querySelector({json.dumps(selector)}); el.value = {json.dumps(value)};"
            " el.dispatchEvent(new Event('change', { bubbles:true })); })()")


class Parts:
    def __init__(self, page, check, lang, pictures):
        self.page, self.check, self.lang, self.pictures = page, check, lang, pictures
        self.singles, self.duets = check.songs()
        self.refused_while_singing = False

    def picture(self, name):
        fits(self.page, name)
        self.page.picture(os.path.join(self.pictures, f"{name}-{self.lang}.png"))

    def titles(self):
        return self.page.js("[...document.querySelectorAll('#songs .song')].map(row => row.dataset.id)")

    def join(self):
        page, base = self.page, self.check.base
        page.go(base + "/")
        page.js(f"localStorage.clear(); sessionStorage.clear(); localStorage.setItem('sofa_lang', '{self.lang}')")
        page.go(base + "/")
        page.until("the join view", shown("#joinView") + f" && document.documentElement.lang === '{self.lang}'")
        type_into(page, "#joinName", PHONES[self.lang])
        press(page, "#joinSend")
        page.until("the songs", shown("#songsView") + " && " + shown("#songs .song"))

    def search(self):
        """The artist's name finds nothing among the titles, and the title nothing among the artists."""
        page, song = self.page, next(row for row in self.singles if row[1] == "Waterloo")
        for text, scope, there in [(song[2], "all", True), (song[2], "artist", True), (song[2], "title", False),
                                   (song[1], "title", True), (song[1], "artist", False)]:
            press(page, f"#scopes [data-scope={scope}]")
            type_into(page, "#search", text)
            page.until(f"{text} in {scope}", f"[...document.querySelectorAll('#songs .song')]"
                       f".some(row => row.dataset.id === {json.dumps(song[0])}) === {json.dumps(there)}")
            if scope == "artist" and there:
                self.picture("p1-search-artist")
        press(page, "#scopes [data-scope=all]")
        type_into(page, "#search", "")

    def filters(self):
        """Every value there is, with its count; of one kind any will do, of several each must fit."""
        page, catalog = self.page, self.check.api("library")
        songs, marked = catalog["songs"], self.check.api("numbers")["songs"]
        values = lambda row: {
            "language": [catalog["languages"][i].lower() for i in row[4]],
            "genre": [catalog["genres"][i].lower() for i in row[5]],
            "decade": [str(row[3] // 10 * 10)] if row[3] else [],
            "favourite": ["1"] if marked.get(row[0], [0] * 5)[4] else [],
        }
        having = {}
        for row in songs:
            for kind, ones in values(row).items():
                for one in ones:
                    having.setdefault((kind, one), set()).add(row[0])
        if len({kind for kind, _ in having}) < (4 if self.check.strict else 1):
            return self.check.skip("filters", "the songs of this library have nothing to filter by")
        chips = "Object.fromEntries([...document.querySelectorAll('#filterGroups [data-value]')].map(b =>" \
                " [b.dataset.kind + '|' + b.dataset.value, Number(b.querySelector('small').textContent)]))"
        shown_counts = lambda: {tuple(key.split("|", 1)): count for key, count in page.js(chips).items()}
        chip = lambda one: f"#filterGroups [data-kind='{one[0]}'][data-value='{one[1]}']"
        assert not page.js(shown("#picked"))
        press(page, "#openFilters")
        page.until("the filters", shown("#filterSheet"))
        assert shown_counts() == {one: len(ids) for one, ids in having.items()}, (shown_counts(), having)
        self.picture("f1-filters")

        # Two of one kind, then one of another
        kinds = lambda kind: sorted((one for one in having if one[0] == kind), key=lambda one: (len(having[one]), one))
        first = next(kind for kind in ("language", "genre", "decade", "favourite") if len(kinds(kind)) > 1)
        one, two = kinds(first)[:2]
        press(page, chip(one))
        assert set(self.titles()) == having[one]
        press(page, chip(two))
        either = having[one] | having[two]
        assert set(self.titles()) == either
        assert page.js("el('filterDone').textContent === counted('sofa.show_songs', %d)" % len(either))
        wanted, on = either, [one, two]
        for other in having:
            if other[0] != first and either & having[other]:
                assert shown_counts()[other] == len(either & having[other]), other
        other = next((o for o in having if o[0] != first and either & having[o]), None)
        if other:
            press(page, chip(other))
            wanted, on = either & having[other], [*on, other]
            assert set(self.titles()) == wanted
        self.picture("f2-filters-chosen")
        press(page, "#filterDone")
        page.until("the list", "!" + shown("#filterSheet"))
        assert page.js("document.querySelectorAll('#picked [data-kind]').length") == len(on)
        self.picture("f3-filtered")

        # With the search, the order, "Surprise me", and after the songs came anew
        for order in page.js("Array.from(el('sort').options, one => one.value)"):
            choose(page, "#sort", order)
            assert set(self.titles()) == wanted
            # The order can be read: as wide as a menu with this one entry
            cut = page.js("(() => { const one = el('sort').cloneNode(); one.id = ''; one.style.cssText = 'position:absolute;flex:none';"
                          " one.append(el('sort').selectedOptions[0].cloneNode(true)); el('sort').after(one);"
                          " const wide = one.offsetWidth; one.remove(); return wide - el('sort').offsetWidth; })()")
            assert cut <= 0, (order, cut)
        choose(page, "#sort", "name")
        some = next(row for row in songs if row[0] in wanted)
        gone = next((row for row in songs if row[0] not in wanted and row[1] != some[1]), None)
        type_into(page, "#search", some[1])
        assert some[0] in self.titles() and set(self.titles()) <= wanted
        if gone:
            type_into(page, "#search", gone[1])
            assert gone[0] not in self.titles()
        type_into(page, "#search", "")
        seen = set()
        for turn in range(len(wanted) + 1):
            press(page, "#another" if turn and len(wanted) > 1 else "#surprise")
            seen.add(page.js("song[0]"))
            if len(wanted) < 2:
                press(page, "#songClose")
        assert seen == wanted, (seen, wanted)
        if len(wanted) > 1:
            press(page, "#songClose")
        page.js("loadLibrary(libraryVersion)")
        page.until("the songs again", "!loadingLibrary")
        assert set(self.titles()) == wanted

        press(page, f"#picked [data-kind='{on[-1][0]}'][data-value='{on[-1][1]}']")
        assert page.js("document.querySelectorAll('#picked [data-kind]').length") == len(on) - 1
        press(page, "#openFilters")
        press(page, "#filterClear")
        assert len(self.titles()) == min(100, len(songs)) and not page.js(shown("#filterClear"))
        press(page, "#filterDone")
        assert not page.js(shown("#picked"))

    def surprise(self):
        page = self.page
        # Few enough to see all of them: none may come twice before that.
        page.js("surprised.clear()")  # The check of the filters had some already
        text = "" if len(self.singles) + len(self.duets) <= 12 else self.singles[0][2]
        type_into(page, "#search", text)
        listed = page.js("foundSongs().map(row => row[0])")
        for turn in range(2):
            seen = []
            for _ in listed:
                press(page, "#another" if seen or turn else "#surprise")
                page.until("a song", shown("#songSheet"))
                seen.append(page.js("song[0]"))
            assert sorted(seen) == sorted(listed), (seen, listed)
        end_of_the_queue_first(page)
        self.picture("p2-surprise")
        press(page, "#songClose")
        type_into(page, "#search", "")
        press(page, "#filters [data-filter=duets]")
        press(page, "#surprise")
        assert page.js("song[9]") == 1, "a duet from the duets"
        press(page, "#songClose")
        press(page, "#filters [data-filter='']")
        # An ordinary song has no "Another one"
        pick_song(page, self.singles[0])
        assert not page.js(shown("#another"))
        end_of_the_queue_first(page)
        press(page, "#songClose")
        type_into(page, "#search", "")

    def listen(self):
        page = self.page
        pick_song(page, self.singles[0])
        press(page, "#listen")
        page.until("it plays", "!listening.paused && listening.currentTime > 0.2 && listening.duration > 30", 20)
        assert page.js("el('listenTotal').textContent") == page.js("clock(listening.duration)")
        # Dragging does not jump; letting go does.
        page.js("var jumps = 0; listening.addEventListener('seeking', () => jumps++)")
        start, middle, end = (place(page, "#listenSeek", x) for x in (0.02, 0.5, 0.8))
        mouse(page, "mousePressed", start)
        before = page.js("jumps")
        for at in (middle, end):
            mouse(page, "mouseMoved", at)
        assert page.js("draggingSong") and page.js("jumps") == before, "jumped while dragging"
        assert page.js("Number(el('listenSeek').value) / listening.duration") > 0.7
        mouse(page, "mouseReleased", end)
        page.until("it goes on where the thumb was let go",
                   "!draggingSong && !listening.seeking && listening.currentTime / listening.duration > 0.7", 20)
        assert page.js("jumps") == before + 1, "one drag, one jump"
        self.picture("p3-listen")
        if page.js(shown("#chorus")):
            press(page, "#chorus")
            page.until("the chorus", "!listening.seeking && Math.abs(listening.currentTime - chorusSec) < 3", 20)
        else:
            self.check.skip("Chorus", "nothing in this song says where it is")
        press(page, "#listenToggle")
        page.until("a pause", "listening.paused")
        press(page, "#listenToggle")
        page.until("it plays on", "!listening.paused")
        press(page, "#songClose")
        page.until("silence with the sheet closed", "listening.paused && !listening.hasAttribute('src')")

        silent = next((row for row in self.singles if row[0] == "toto"), None)
        if silent:
            pick_song(page, silent)
            press(page, "#listen")
            page.until("it says there is no sound", shown("#listenError") + " && el('listenError').textContent.length > 5")
            press(page, "#readWords")
            page.until("it says there are no words", "el('words').textContent === t('sofa.words_none')")
            self.picture("p5-no-sound-no-words")
            press(page, "#songClose")
        else:
            self.check.skip("a song without sound", "none in this library")

    def words(self):
        page = self.page
        pick_song(page, self.singles[0])
        press(page, "#readWords")
        page.until("the words", shown("#words") + " && document.querySelectorAll('#words > div').length >= 2")
        assert not page.js("document.querySelector('#words .whose') !== null"), "only a duet says whose line it is"
        press(page, "#songClose")
        pick_song(page, self.duets[0])
        press(page, "#readWords")
        page.until("whose line it is", "document.querySelectorAll('#words .whose').length >= 2")
        self.picture("p4-words-duet")
        press(page, "#songClose")
        type_into(page, "#search", "")

    def chosen(self):
        return self.page.js("Array.from(document.querySelectorAll('#voices button.on'), b => b.dataset.singer)")

    def saved(self, entry):
        return self.check.api("controls")["singers"][entry["id"]]

    def everybody(self):
        """All of tonight's singers are chosen from the start; who sings a queued song can be changed until it is gone."""
        page, check, me = self.page, self.check, PHONES[self.lang]
        others = ["Bea", "Cyd", "Dot", "Eve"]
        look = lambda count: page.until("the singers", f"refresh().then(() => state.singers.length === {count})")
        single, duet = self.singles[0], self.duets[0]
        pick_song(page, single)
        assert self.chosen() == [me]
        press(page, "#songClose")
        for name in others[:3]:
            check.api("singers", action="add", name=name)
        look(4)
        pick_song(page, single)
        assert self.chosen() == [me, *others[:3]]
        press(page, "#songClose")
        pick_song(page, duet)
        voices = page.js("Array.from(document.querySelectorAll('#voices button.on'), b => [b.dataset.singer, b.dataset.voice])")
        assert dict(voices) == {me: "0", "Bea": "1", "Cyd": "0", "Dot": "1"}, voices
        self.picture("w1-duet")
        press(page, "#songClose")

        # One more than can sing: who holds a microphone is in
        check.api("singers", action="add", name="Eve")
        mic = wait_for("a microphone", lambda: next((m["mic"] for m in check.api("state")["mics"] if m["usable"]), None))
        check.api("mics", action="take", mic=mic, name="Eve")
        look(5)
        pick_song(page, single)
        assert self.chosen() == [me, "Bea", "Cyd", "Eve"], self.chosen()
        press(page, "#voices [data-singer=Dot]")
        assert page.js("el('songError').textContent === t('sofa.most_singers', 4)")
        press(page, "#voices [data-singer=Bea]")
        press(page, "#voices [data-singer=Dot]")
        assert self.chosen() == [me, "Cyd", "Dot", "Eve"]
        before = check.queue()
        press(page, "#singLater")
        page.until("added", "!" + shown("#songSheet"))
        first = check.added(before, single)
        assert {one["name"] for one in self.saved(first)} == {me, "Cyd", "Dot", "Eve"}
        second = self.queue_from_page(duet)

        # In the queue
        def open_entry(entry):
            tab(page, "queueView")
            row = f"#queued [data-id={json.dumps(entry['id'])}]"
            page.until("it is in the queue", "refreshControls().then(() => " + shown(row) + ")")
            press(page, row)
            page.until("its sheet", shown("#queueSheet") + " && " + shown("#queuedSingers #voices"))
        order = [row["id"] for row in check.queue()]
        open_entry(first)
        assert self.chosen() == [me, "Cyd", "Dot", "Eve"] and not page.js(shown("#queuedSave"))
        press(page, "#voices [data-singer=Eve]")
        press(page, "#voices [data-singer=Dot]")
        page.js("refresh()")
        self.picture("w2-queued")
        press(page, "#queuedSave")
        page.until("saved", "!" + shown("#queueSheet"))
        assert {one["name"] for one in self.saved(first)} == {me, "Cyd"}
        open_entry(second)
        page.until("both voices", "document.querySelectorAll('#voices .lbl').length === 2")
        press(page, "#voices [data-singer=Bea][data-voice='0']" if {"name": "Bea", "voice": 1} in self.saved(second)
              else "#voices [data-singer=Bea][data-voice='1']")
        was = self.saved(second)
        press(page, "#queuedSave")
        page.until("saved", "!" + shown("#queueSheet"))
        now = self.saved(second)
        assert now != was and any(one["name"] == "Bea" for one in now), (was, now)
        assert [row["id"] for row in check.queue()] == order, "each keeps its place"

        # Gone meanwhile
        open_entry(first)
        press(page, f"#voices [data-singer={me}]")
        check.api("control", action="remove-queue", songId=first["id"])
        press(page, "#queuedSave")
        page.until("it says so", f"!{shown('#queueSheet')} && el('toast').textContent === t('sofa.singers_late', {json.dumps(first['title'])})")
        self.picture("w3-gone")
        check.api("control", action="remove-queue", songId=second["id"])
        for name in others:
            check.api("singers", action="remove", name=name)
        look(1)
        tab(page, "songsView")
        type_into(page, "#search", "")

    def many(self):
        """One phone queues many, also the same song again, and twice in a row."""
        page, check = self.page, self.check
        all_songs = self.singles + self.duets
        wanted = [all_songs[0], all_songs[0]] + [all_songs[i % len(all_songs)] for i in range(MANY - 2)]
        entries = []
        for song in wanted:
            before = check.queue()
            pick_song(page, song)
            page.until("who sings", shown("#songSheet"))
            if not page.js("document.querySelector('#voices button.on') !== null"):
                press(page, f'#voices button[data-singer="{PHONES[self.lang]}"]')
            press(page, "#singLater")
            page.until(f"{song[1]} added", "!" + shown("#songSheet"))
            entries.append(check.added(before, song))
        assert len({entry["id"] for entry in entries}) == MANY, "each is an entry of its own"
        tab(page, "queueView")
        page.until("all of them in the queue", f"document.querySelectorAll('#queued .song').length >= {MANY}")
        self.picture("p6-many")
        for entry in entries:
            check.api("control", action="remove-queue", songId=entry["id"])
        tab(page, "songsView")
        type_into(page, "#search", "")

    def music(self):
        page = self.page
        for view, name in [("queueView", "p7-music-queue"), ("controlsView", "p8-music-controls")]:
            tab(page, view)
            card = f"#{view} .music"
            page.until("the music between songs", shown(card))
            self.picture(name)
        toggle = "#controlsView .music .toggle"
        page.until("the switch", "!changingMusic")
        was = page.js("state.backgroundEnabled")
        for wanted in (not was, was):
            press(page, toggle)
            page.until(f"music {wanted}", f"!changingMusic && state.backgroundEnabled === {json.dumps(wanted)} && document"
                       f".querySelector('{toggle}').getAttribute('aria-pressed') === '{json.dumps(wanted)}'")
        if not was:
            press(page, toggle)
            page.until("music on", "!changingMusic && state.backgroundEnabled")
        try:
            page.until("its title", "!!state.backgroundTrack")
        except AssertionError:
            self.check.skip("another piece of music", "this session has none")
            return
        before = page.js("state.backgroundTrack")
        assert before in page.js("document.querySelector('#controlsView .music .track').textContent")
        press(page, "#controlsView .music .x")
        page.until("another one", f"!changingMusic && state.backgroundTrack && state.backgroundTrack !== {json.dumps(before)}")

    def queue_from_page(self, song):
        before = self.check.queue()
        tab(self.page, "songsView")
        pick_song(self.page, song)
        self.page.until("who sings", shown("#songSheet"))
        if not self.page.js("document.querySelector('#voices button.on') !== null"):
            press(self.page, f'#voices button[data-singer="{PHONES[self.lang]}"]')
        press(self.page, "#singLater")
        self.page.until("added", "!" + shown("#songSheet"))
        type_into(self.page, "#search", "")
        return self.check.added(before, song)

    def sing(self, entry):
        """Started from the phone, and sung to its end."""
        page, check = self.page, self.check
        wait_for("the button to start " + entry["title"], lambda: check.active(check.api("controls"))
                 and check.current(check.api("controls"), entry), 25)
        # Only a song with a voice in it counts for the evening: one sings from the countdown to the scores.
        over, voice = threading.Event(), None
        if check.voice_command:
            slot = next(mic["mic"] for mic in check.api("state")["mics"] if mic["usable"])

            def sings():
                while not over.is_set():
                    subprocess.run(shlex.split(check.voice_command), env=dict(os.environ, SOFA_MIC=str(slot)),
                                   stdout=subprocess.DEVNULL, timeout=10, check=True)

            voice = threading.Thread(target=sings, daemon=True)
            voice.start()
        page.until("the song is on", "refresh().then(() => state.nowPlaying !== null)")
        assert not page.js(shown("#rateCard")), "the card goes when the next song starts"
        for view in ("queueView", "controlsView"):
            tab(page, view)
            # The real songs take two seconds: this one may be over by now.
            assert not page.js(f"state.nowPlaying !== null && {shown(f'#{view} .music')}"), "music card while a song runs"
        if check.strict and not self.refused_while_singing:
            code = page.js("fetch('/api/evening', { method:'POST', headers:{ 'Content-Type':'application/json' },"
                                " body:'{\"action\":\"end\"}' }).then(r => r.json()).then(r => r.code)")
            assert code == "in_song", code
            self.refused_while_singing = True
        tab(page, "songsView")
        page.until("the scores and the stars", shown("#rateCard") + " && " + shown("#closeResult"), 40)
        over.set()
        if voice:
            voice.join(timeout=10)

    def after_a_song(self):
        page, check = self.page, self.check
        short = [row for row in self.singles if row[1] in ("Waterloo", "Africa")]
        first, second = (self.queue_from_page(song) for song in short)
        tab(page, "queueView")
        press(page, "#startNext")
        self.sing(first)
        assert short[0][1] in page.js("el('rateSong').textContent")
        assert page.js("document.querySelectorAll('#rateCard [data-stars]').length") == 10
        for card, stars in [("rateLiked", 5), ("rateAccuracy", 3), ("rateLiked", 4)]:
            press(page, f"#{card} [data-stars='{stars}']")
            page.until("the stars", f"document.querySelectorAll('#{card} button.on').length === {stars}")
        page.until("kept on the TV's computer", "fetch('/api/state?client=' + client).then(r => r.json())"
                   ".then(s => s.rating.liked === 4 && s.rating.accuracy === 3)")
        self.picture("p9-rate")
        for view in ("homeView", "queueView", "controlsView", "songsView"):
            tab(page, view)
            assert page.js(shown("#rateCard")), view

        # The numbers followed: in the sheet, and in each order of the list.
        song_id = short[0][0]
        page.until("the new numbers", f"numbersOf({json.dumps(song_id)})[2] === 4")
        press(page, "#rateClose")
        page.until("the card closed", "!" + shown("#rateCard"))
        for order in ("plays", "liked", "accuracy"):
            choose(page, "#sort", order)
            assert self.titles()[0] == song_id, order
            assert page.js("document.querySelector('#songs .song .n').textContent")
            if order == "liked":
                self.picture("p10-sorted")
        choose(page, "#sort", "name")
        pick_song(page, short[0])
        facts = page.js("el('songFacts').textContent")
        assert facts.count("·") == 3 and "4" in facts and "3" in facts, facts
        self.picture("p11-numbers")
        press(page, "#songClose")
        type_into(page, "#search", "")

        # The next song from the result, without closing it first.
        assert page.js(shown("#closeResult"))
        tab(page, "queueView")
        self.picture("p12-next-from-result")
        press(page, "#startNext")
        page.until("the result closed by itself", "!" + shown("#closeResult"))
        self.sing(second)
        press(page, "#closeResult")
        page.until("the scores closed", "!state.resultOpen && !" + shown("#closeResult"))
        press(page, "#rateClose")

    def end(self):
        page, check = self.page, self.check
        tab(page, "homeView")
        page.js("refreshTonight()")
        page.until("tonight's evening", shown("#endEvening"))
        press(page, "#endEvening")
        self.picture("p13-end-question")
        press(page, "#eveningAsk button:last-child")
        assert check.api("tonight")["session"], "a question first"
        press(page, "#endEvening")
        press(page, "#eveningEnd")
        page.until("the summary", shown("#eveningSummary") + " && document.querySelectorAll('#eveningSongs .it').length > 0")
        self.picture("p14-evening-summary")
        press(page, "#eveningClose")
        page.until("a new evening asks for names", shown("#joinView") + " && !state.canEnd")
        assert not check.api("tonight")["session"]

    def run(self):
        self.join()
        for part in (self.search, self.filters, self.surprise, self.listen, self.words, self.everybody, self.many, self.music, self.after_a_song, self.end):
            part()
            print(f"{self.lang}: {part.__name__} works", flush=True)


def speed(page, base, slower, most_ms):
    """How long a tap takes on a slow phone with hundreds of songs, until the screen is laid out anew."""
    page.go(base + "/")
    page.until("the songs", shown("#songs .song"))
    page.send("Emulation.setCPUThrottlingRate", {"rate": slower})
    print(page.js("library.length"), f"songs, a processor {slower} times slower:")
    steps = {
        "a letter in the search": "el('search').value = 'song 1'; el('search').dispatchEvent(new Event('input'))",
        "search emptied": "el('search').value = ''; el('search').dispatchEvent(new Event('input'))",
        "most sung": "el('sort').value = 'plays'; showSongs(true)",
        "best liked": "el('sort').value = 'liked'; showSongs(true)",
        "by name": "el('sort').value = 'name'; showSongs(true)",
        "a song opened": "openSong(library[300])",
        "surprise me": "surpriseMe()",
        "the filters opened": "closeSong(); openFilters()",
        "three filters chosen": "clearFilters(); togglePick('language', 'language 1'); togglePick('genre', 'genre 3'); togglePick('decade', 1990)",
        "a letter with filters": "el('search').value = 's'; el('search').dispatchEvent(new Event('input'))",
    }
    slow = {}
    for name, code in steps.items():
        took = page.js(f"""(() => {{ const times = [];
            for (let i = 0; i < 5; i++) {{ const from = performance.now(); {code}; document.body.offsetHeight;
              times.push(performance.now() - from); }}
            return times.sort((a, b) => a - b)[2]; }})()""")
        print(f"  {name}: {took:.0f} ms", flush=True)
        if took > most_ms:
            slow[name] = took
    numbers = page.js("fetch('/api/numbers').then(async r => { const from = performance.now(); await r.json();"
                      " const e = performance.getEntriesByType('resource').filter(e => e.name.includes('/api/numbers')).pop();"
                      " return [performance.now() - from, e?.encodedBodySize] })")
    print(f"  all numbers: {numbers[0]:.0f} ms, {numbers[1]} bytes", flush=True)
    page.send("Emulation.setCPUThrottlingRate", {"rate": 1})
    assert not slow, slow


def main():
    args = arguments(pictures=True)
    program = browser()
    if not program:
        print("no headless browser here: set SOFA_BROWSER", file=sys.stderr)
        return 2
    os.makedirs(args.pictures, exist_ok=True)
    check = Check(args)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        page = Browser(program, profile)
        lang = None
        try:
            page.open_page()
            if os.getenv("SOFA_SPEED"):
                lang = "en"
                Parts(page, check, lang, args.pictures).join()
                speed(page, args.base, 6, 250)
                return 0
            for lang in [args.language] if args.language else PHONES:
                Parts(page, check, lang, args.pictures).run()
        except Exception:
            page.picture(os.path.join(args.pictures, f"failed-{lang}.png"))
            raise
        finally:
            page.close()
            check.report()
    return 0


if __name__ == "__main__":
    sys.exit(main())
