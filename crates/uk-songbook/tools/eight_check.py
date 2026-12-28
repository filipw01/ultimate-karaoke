#!/usr/bin/env python3
"""Five to eight singers on a phone of 360 px, with more than four microphones, in a real browser.

    eight_check.py <address of the tests' own songbook> <folder for the pictures> [--language pl] [--settings | --few]

Everybody chosen, a duet of any split, my place on the TV by the table of cases the TV has too, and every page that shows singers:
nothing cut off, nothing over something else, every button as large as a finger. Works against the test's own app only
(tests/songbook/fake_app.rs), with five, six, seven or eight microphones, whose numbers may have gaps. `--settings`: only the page
of the TV's settings, which the test's app has while it is not simulating an evening. `--few`: the test's app with its own four
microphones, where only a duet of both voices changes anything: my place on the TV.
"""

import sys
sys.dont_write_bytecode = True
import json
import os
import tempfile
from pathlib import Path

from phone_check import Check, arguments
from parts_check import press
from sofa_check import CHOSEN_VOICES, Browser, browser, open_stage, open_who, person, pick_song, settled, shown, stage, type_into
from stage_check import BENT, HEIGHT, NAMES, TEXTS, WIDTH, Stage

CASES = Path(__file__).resolve().parents[3] / "packages/game-view/test/rows-cases.json"
OTHERS = ["Aleksandra-Wiktoria", "Maksymilian", "Kuba", "Tomek", "Basia", "Igor", "Zofia"]
# Elements whose text is wider or higher than they are
CUT = """[...document.querySelectorAll(%s)].filter(one => one.checkVisibility() && !one.closest('.sr') && getComputedStyle(one).overflowX !== 'visible' && !one.matches('select, input')
    && !['auto', 'scroll'].includes(getComputedStyle(one).overflowY) && !['auto', 'scroll'].includes(getComputedStyle(one).overflowX) && one.textContent.trim()
    && !one.querySelector('.back') && (one.scrollWidth > one.clientWidth + 1 || one.scrollHeight > one.clientHeight + 2)).map(one => one.className + ': ' + one.textContent.slice(0, 60))"""

# The texts and which of them lie over each other. What stays in place while the rest is scrolled below it is compared with its own only.
OVER = """(where => {
  const texts = """ + TEXTS % "where" + """, held = [];
  const all = [...document.querySelector(where).querySelectorAll('*')].filter(one => ['sticky', 'fixed'].includes(getComputedStyle(one).position));
  const layer = one => all.findIndex(box => { const r = box.getBoundingClientRect(); return one.x >= r.x && one.x < r.right && one.y >= r.y - 14 && one.y < r.bottom; });
  const meets = (a, b) => Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x) > 1 && Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y) > 4;
  texts.forEach((a, i) => texts.slice(i + 1).forEach(b => { if (layer(a) < 0 && layer(b) < 0 && meets(a, b)) held.push([a.text, b.text]); }));
  return [texts, held];
})(%s)"""


class Eight(Stage):
    def looks(self, where, name):
        """Notes what in `where` is cut or lies over something else, and takes a picture."""
        page = self.page
        page.js("document.fonts.ready.then(() => null)")
        cut = page.js(CUT % json.dumps(where + " *"))
        if cut:
            # A long title ends in dots on the running song's line, as with four; so do the names under the next song's with four
            dots = {": " + (page.js("songOnStage()?.title") or "")}
            if self.most == 4:
                dots.add(": " + (page.js("document.querySelector('#stage .open small')?.textContent") or ""))
            cut = [text for text in cut if text not in dots]
        texts, over = page.js(OVER % json.dumps(where))
        outside = [one["text"] for one in texts if one["x"] < 0 or one["x"] + one["w"] > self.width + 1]
        self.faults += [(name, what, found) for what, found in (("cut", cut), ("over each other", over), ("outside", outside)) if found]
        self.picture("phone-" + name)

    def table(self):
        """The rows are worked out as on the TV."""
        page = self.page
        page.until("the second script", "Boolean(eight) && typeof rowPlan === 'function'")
        cases = json.loads(CASES.read_text())
        assert len(cases) > 50
        for case in cases:
            voices = [voice - 1 for voice in case["voices"]] if case["voices"] else [None] * case["singers"]
            plan = page.js(f"rowPlan({json.dumps(voices)})")
            rows = [[] for _ in range(plan["rows"])]
            for i, place in sorted(enumerate(plan["places"]), key=lambda one: one[1]["column"]):
                rows[place["row"]].append(i + 1)
                assert place["column"] == len(rows[place["row"]]) - 1, (case, plan)
            assert all(place["of"] == len(rows[place["row"]]) for place in plan["places"]), (case, plan)
            assert plan["apart"] == (len(set(voices)) == 2), (case, plan)
            assert (rows[:plan["above"]], rows[plan["above"]:]) == (case["above"], case["below"]), (case, plan)

    def everybody(self):
        """All are chosen at first, one for each microphone; one more is refused, in words."""
        page = self.page
        for name in OTHERS:
            self.check.api("singers", action="add", name=name)
        page.js("refresh()")
        pick_song(page, self.singles[0])
        self.looks("#songSheet", "song-sheet")
        open_who(page)
        assert page.js("chosen.length") == self.most and page.js("chosen[0].name") == self.me, page.js("chosen")
        self.looks("#whoSheet", "who-sings")
        press(page, "#whoDetails")
        page.until("how hard for each", "document.querySelectorAll('#voices .level').length === chosen.length")
        self.looks("#whoSheet", "who-sings-details")
        press(page, "#whoDetails")
        self.check.api("singers", action="add", name="Zed")
        page.until("one more", "refresh().then(() => document.querySelector('#voices [data-person=Zed]') !== null)")
        page.js("[...document.querySelectorAll('#voices .pick[aria-checked=false]')].at(-1).click()")
        assert page.js(f"chosen.length === {self.most} && el('whoError').textContent === t('sofa.most_singers', {self.most})"), page.js("el('whoError').textContent")
        self.check.api("singers", action="remove", name="Zed")
        page.js("refresh()")
        # How many there may be, in words; a refusal of the TV says the same
        said = page.js("[t('sofa.queue_singers'), T['eight.singers'], T['sofa.queue_singers']]")
        assert said[0] == said[1] != said[2], said
        four = page.js("(all => { state.mics = all.slice(0, 4); const said = t('sofa.queue_singers'); state.mics = all; return said; })(state.mics)")
        assert four == said[2], four
        # One less, and back
        first = "#voices .pick[aria-checked=true]"
        press(page, first)
        assert page.js("chosen.length") == self.most - 1
        assert str(self.most - 1) in page.js("el('whoAdd').textContent")
        page.js("closeSheets()")

    def order(self, song, singers, voices=None):
        """Puts a song into the queue for the first so many singers, me among them."""
        chosen = [{"name": name, **({} if voices is None else {"voice": voices[i]})} for i, name in enumerate(singers)]
        self.page.js(f"enqueue(charts.get({json.dumps(song[0])}), {json.dumps(chosen)}, false).then(() => Promise.all([refresh(), refreshControls()])).then(hideToast)")

    def empty_queue(self):
        self.page.js("refreshControls().then(() => Promise.all(controls.queue.map(one => control({ action:'remove-queue', songId:one.id })))).then(() => Promise.all([refresh(), refreshControls()]))")

    def my_place(self):
        """What the picture of the TV shows: the rows, mine in the colour of my microphone, and the words."""
        return self.page.js("""[...document.querySelectorAll('.e-tv > span')].map(row => row.className === 'e-words' ? 'words'
            : [...row.children].map(one => one.classList.contains('mb') ? 'me' : '-').join(''))""")

    def seat(self):
        """My place by the plan the TV sent: the picture of the TV has it, and the words name it. The rows are the page's own,
        which `table` holds to the TV's table."""
        page = self.page
        takes = sorted((take for take in page.js("state.next.takes") if take["mic"]), key=lambda take: take["mic"])
        me = next(i for i, take in enumerate(takes) if take["name"] == self.me)
        plan = page.js(f"rowPlan({json.dumps([take['voice'] for take in takes])})")
        rows = [[i for _, i in sorted((place["column"], i) for i, place in enumerate(plan["places"]) if place["row"] == row)]
                for row in range(plan["rows"])]
        shown_rows = ["".join("me" if i == me else "-" for i in row) for row in rows]
        words = ["words"]
        wanted = words + shown_rows + words if plan["apart"] else shown_rows[:plan["above"]] + words + shown_rows[plan["above"]:]
        assert self.my_place() == wanted, (self.my_place(), wanted)
        place = plan["places"][me]
        row = "bottom" if place["row"] == plan["rows"] - 1 else ["top", "second", "third"][place["row"]]
        side = "full" if place["of"] == 1 else "left" if not place["column"] else "right" if place["column"] == place["of"] - 1 else "middle"
        said = page.js("document.querySelector('.e-place b').textContent")
        assert said == page.js(f"t('eight.place', t('eight.row_{row}'), t('eight.side_{side}'))"), (said, row, side)
        if plan["apart"]:
            voice = takes[me]["voice"]
            said = page.js("document.querySelector('.e-place small').textContent")
            words = "eight.lower_words" if voice else "eight.upper_words"
            assert said == page.js(f"t('{words}', {json.dumps(takes[me]['voiceName'])} || partName(songToCome().row[8], {voice}))"), said
        return plan

    def places(self):
        """With five and more the stage says where on the TV I am; with four it does not."""
        page, all_of_us = self.page, [self.me] + OTHERS
        type_into(page, "#search", "")
        page.js("el('search').blur(), closeOpened(), closeSheets(), openTab('songsView'), scrollTo(0, 0)")
        self.order(self.singles[0], all_of_us[:4])
        stage(page, "next")
        assert page.js("document.querySelector('.e-place')") is None, "four singers"
        assert self.page.js("document.querySelectorAll('#stage [data-take]').length") == 1
        self.empty_queue()
        for count in (5, 7, 8):
            if count > self.most:
                continue
            # Everybody holds a microphone, and I the last one: the full row of an odd number
            self.order(self.singles[0], all_of_us[1:count] + [self.me])
            page.until("planned", "refresh().then(() => document.querySelector('.e-tv .mb') !== null)")
            self.seat()
            said = page.js("document.querySelector('.e-place').textContent")
            assert page.js("t('eight.your_place')") in said and page.js("namesOf(songToCome().singers)") in page.js("el('stage').textContent"), said
            assert str(count - 1) in page.js("namesOf(songToCome().singers)")
            settled(page)
            self.looks("#stage", f"next-{count}")
            self.readable("next")
            open_stage(page)
            assert page.js("document.querySelectorAll('#opened .takes button').length") == count
            self.looks("#opened", f"next-{count}-opened")
            page.js("closeOpened()")
            self.empty_queue()

    def both_voices(self):
        """Any split of the voices, chosen by hand: nobody stands with the other voice. Five and three of eight in rows of three."""
        page, count = self.page, self.most
        pick_song(page, self.duets[0])
        open_who(page)
        assert page.js("chosen.length") == count
        self.looks("#whoSheet", "duet-who-sings")
        # Short names stand above the signs they belong to
        page.js("window.PARTS = picking.parts, picking.parts = ['Mara', 'Joe'], showVoices()")
        over = page.js("[...document.querySelectorAll('#whoParts > span')].map((name, i) => { const a = name.getBoundingClientRect(),"
                       " b = document.querySelectorAll('#voices .e-ud button')[i].getBoundingClientRect(); return Math.abs(a.x + a.width / 2 - b.x - b.width / 2); })")
        assert len(over) == 2 and max(over) <= 4, over
        self.looks("#whoSheet", "duet-who-sings-short")
        page.js("picking.parts = PARTS, showVoices()")
        # The first five in the upper voice, the others in the lower one
        order = [self.me] + OTHERS[:count - 1]
        for i, name in enumerate(order):
            press(page, person(name) + f" .e-ud [data-voice='{0 if i < 5 else 1}']")
        assert dict(page.js(CHOSEN_VOICES)) == {name: 0 if i < 5 else 1 for i, name in enumerate(order)}
        press(page, "#swapVoices")
        assert dict(page.js(CHOSEN_VOICES))[self.me] == 1
        press(page, "#swapVoices")
        self.looks("#whoSheet", f"duet-5-{count - 5}")
        press(page, "#whoAdd")
        page.until("added", "!" + shown("#songSheet"))
        type_into(page, "#search", "")
        page.js("el('search').blur(); scrollTo(0, 0), hideToast()")
        page.until("planned", "refresh().then(() => document.querySelector('.e-tv .mb') !== null)")
        plan = self.seat()
        assert plan["apart"] and plan["rows"] <= 4, plan
        # Five upper ones: three and two
        assert max(place["of"] for place in plan["places"]) == 3, plan
        settled(page)
        self.looks("#stage", f"duet-5-{count - 5}-next")
        open_stage(page)
        assert page.js("document.querySelectorAll('#opened .takes .e-sg').length") == count
        self.looks("#opened", f"duet-5-{count - 5}-opened")
        # Edited while it waits: I go over to the lower voice, and the place follows
        press(page, "#nextWho")
        press(page, person(self.me) + " .e-ud [data-voice='1']")
        page.until("kept", "refresh().then(() => state.next.takes.find(take => take.name === state.me).voice === 1)")
        press(page, "#whoClose")
        page.js("closeOpened()")
        page.until("the lower words", "document.querySelector('.e-place small').textContent === t('eight.lower_words', partName(songToCome().row[8], 1))")
        self.seat()
        settled(page)
        self.looks("#stage", f"duet-4-{count - 4}-next")
        # All but one with the first voice
        self.empty_queue()
        self.order(self.duets[0], order[1:] + [self.me], [0] * (count - 1) + [1])
        page.until("planned", "refresh().then(() => state.next?.takes.length === state.mics.length && document.querySelector('.e-tv .mb') !== null)")
        # Three, two and two above one of eight; three and two above one of six
        assert self.seat()["rows"] == (4 if count == 8 else 3)
        settled(page)
        self.looks("#stage", f"duet-{count - 1}-1-next")

    def few(self):
        """Four microphones: a duet of both voices shows my place on the TV; everything else is as it was, "Who sings?" too."""
        page, others = self.page, OTHERS[:3]
        for name in others:
            self.check.api("singers", action="add", name=name)
        page.js("refresh()")
        everybody = [self.me] + others
        came = "performance.getEntriesByName(location.origin + '/sofa-eight.js').length"

        def planned(song, singers, voices):
            self.empty_queue()
            page.until("nothing waits", "refresh().then(() => !state.next?.takes.length)")
            self.order(song, singers, voices)
            stage(page, "next")
            page.until("planned", f"refresh().then(() => state.next?.takes.length === {len(singers)})")
        def one_voice(name):
            """The next song of one voice, as a picture."""
            planned(self.singles[0], everybody, None)
            page.js("hideToast(), scrollTo(0, 0)")
            settled(page)
            self.looks("#stage", name)
            return Path(self.pictures, f"phone-{name}-{self.lang}{self.size}.png").read_bytes()
        before = one_voice("few-one-voice")
        assert page.js(came) == 0 and page.js("document.querySelector('.e-place')") is None
        for voices in ([0, 0, 1], [0, 0, 0, 1], [1, 1, 1, 0], [0, 1], [1, 1, 0, 0]):
            name = f"few-{voices.count(0)}-{voices.count(1)}"
            planned(self.duets[0], everybody[:len(voices)], voices)
            page.until("my place", "refresh().then(() => document.querySelector('.e-tv .mb') !== null)")
            # Lanes side by side are for five and more
            plan = self.seat()
            assert plan["apart"] and plan["rows"] == len(voices) and all(place["of"] == 1 for place in plan["places"]), plan
            settled(page)
            self.looks("#stage", f"{name}-next")
            open_stage(page)
            assert page.js("document.querySelectorAll('#opened .takes .e-sg').length") == len(voices)
            self.looks("#opened", f"{name}-opened")
            page.js("closeOpened()")
        self.table()
        # Everybody took the same voice, and a song of one: no place, no signs
        for song, voices in ((self.duets[0], [0, 0, 0]), (self.singles[0], None)):
            planned(song, everybody[:3], voices)
            page.until("no place", "refresh().then(() => document.querySelector('#stage [data-take]') !== null && !document.querySelector('.e-place'))")
            open_stage(page)
            assert page.js("document.querySelector('#opened .e-sg')") is None
            page.js("closeOpened()")
        # The second script is there now: not one pixel of a song of one voice is other than before
        assert one_voice("few-one-voice-after") == before
        self.empty_queue()
        # "Who sings?" keeps its own look, for a duet too, though the second script is there
        assert page.js(came) == 1
        pick_song(page, self.duets[0])
        open_who(page)
        assert page.js("document.querySelectorAll('#voices .seg').length") > 0
        assert page.js("el('whoDetails') === null && el('whoParts') === null && !document.querySelector('.e-ud') && !el('whoTitle').parentNode.contains(el('swapVoices'))")
        self.looks("#whoSheet", "few-who-sings")
        page.js("closeSheets()")

    def queue(self):
        """The queue holds all their names, in a duet behind the sign of their voice."""
        page, all_of_us = self.page, [self.me] + OTHERS[:self.most - 1]
        self.order(self.singles[0], all_of_us)
        self.order(self.duets[0], all_of_us, [0, 1, 1, 0, 0, 0, 0, 1])
        page.js("openTab('queueView'), scrollTo(0, 0)")
        page.until("two more", "document.querySelectorAll('#queued .entry').length === 2")
        assert page.js("document.querySelectorAll('#queued .e-vc').length") == 2
        for row in page.js("[...document.querySelectorAll('#queued .entry .who')].map(one => one.textContent)"):
            assert all(name in row for name in OTHERS[:self.most - 1]), row
        settled(page)
        self.looks("#queued", "queue")

    def sung(self):
        """While they sing, and when it is over."""
        page = self.page
        page.js("openTab('songsView')")
        settled(page)
        page.js("void (window.KEPT = null, BEND.controls = it => { if (['countdown', 'playing'].includes(it.playback) && it.title) window.KEPT ??= { ...it, start:null, playback:'playing' }; Object.assign(it, KEPT); })")
        press(page, "#startNext")
        page.until("it runs", "Promise.all([refresh(), refreshControls()]).then(() => KEPT !== null && stageKind() === 'singing')")
        self.looks("#stage", "singing")
        open_stage(page)
        assert page.js("document.querySelectorAll('#opened .takes [data-key^=p]').length === state.mics.length && document.querySelectorAll('#opened .takes .e-sg').length === state.mics.length")
        self.looks("#opened", "singing-opened")
        page.js("openMore()")
        page.until("more", shown("#duetLine"))
        self.looks("#moreSheet", "singing-more")
        page.js("closeSheets(), closeOpened()")
        self.bend("controls")
        page.until("it can be rated", "Promise.all([refresh(), refreshControls()]).then(() => stageKind() === 'rate')", 20)
        settled(page)
        self.looks("#stage", "rating")
        press(page, "#rateClose")

    def evening(self):
        """Tonight's ranking, what was sung, and the summary, with eight singers."""
        page, names = self.page, json.dumps([self.me] + OTHERS)
        self.bend("tonight", f"const all = {names}, slots = state.mics.map(mic => mic.mic), at = i => slots[i % slots.length];"
                  " it.singers = all.map((name, i) => ({ ...it.singers[0], name, mic:null, playerId:at(i), score:98760 - 9010 * i, songs:3, average:.9 - i / 10 }));"
                  " const song = { songId:'queen', title:'Don\\'t Stop Me Now', artist:'Queen', startedAt:'2026-12-19T20:00:00Z', ...it.songs[0] };"
                  " it.songs = [{ ...song, singers:all.map((name, i) => ({ share:.5, voice:0, ...song.singers?.[0], name, playerId:at(i), score:98760 - 9010 * i })) }]; window.TONIGHT = it;")
        page.js("openTab('homeView')")
        page.until("the ranking", "refreshTonight().then(() => document.querySelectorAll('#scores .ev-rank').length === 8)")
        page.js("scrollTo(0, 0)")
        self.looks("#homeView", "tonight")
        page.js("openSub('sungView')")
        page.until("what was sung", "document.querySelectorAll('#sungSongs .ev-pts > span').length === 8")
        self.looks("#sungView", "sung")
        page.js("showOver({ ...TONIGHT, best:TONIGHT.songs[0].singers[0], bestTitle:TONIGHT.songs[0].title, bestArtist:TONIGHT.songs[0].artist })")
        page.until("the summary", shown("#overView"))
        assert page.js("document.querySelectorAll('#overSingers > div').length") == 8
        self.looks("#overView", "evening-over")
        page.js("el('overView').hidden = true, tab = 'homeView', show()")
        self.bend("tonight")

    def people(self):
        """Eight microphones to take or give, and in the settings."""
        page = self.page
        page.js("openTab('peopleView'), scrollTo(0, 0)")
        slots = page.js("[...document.querySelectorAll('#mics .pp-slot')].map(one => Number(one.dataset.slot))")
        assert slots == self.slots, slots
        self.looks("#peopleView", "people")
        # The last one, whatever its number
        press(page, f"#mics [data-slot='{self.slots[-1]}'] .btn")
        page.until("to whom", shown("#micSheet"))
        self.looks("#micSheet", "microphone")
        press(page, "#micPeople [data-singer='Kuba']")
        page.until("Kuba has it", f"refresh().then(() => micOf({self.slots[-1]}).holder === 'Kuba')")
        page.js("openTab('songsView')")

    def settings(self):
        """The microphones in the TV's settings, whatever their numbers."""
        page = self.page
        page.js("openTab('homeView'), openSub('roomView')")
        page.until("the settings", "!roomBusy && " + shown("#roomBody [data-page=microphones]"))
        press(page, "#roomBody [data-page=microphones]")
        shown_slots = page.js("[...document.querySelectorAll('.ev-mics button')].map(one => Number(one.dataset.slot))")
        assert shown_slots == self.slots, shown_slots
        press(page, f".ev-mics [data-slot='{self.slots[-1]}']")
        page.until("its colour", shown(f"[data-setting='{self.slots[-1]}.room_color'] [aria-checked=true]"))
        self.looks("#roomView", "settings")
        page.js("openTab('songsView')")

    def makers(self):
        """A song that is being prepared takes as many."""
        page = self.page
        page.js("openTab('makeView'), openMakers()")
        page.until("who sings it", shown("#whoSheet"))
        assert page.js("chosen.length") == self.most
        first = "#voices .pick[aria-checked=true]"
        press(page, first)
        page.until("one less", f"makers.length === {self.most - 1}")
        press(page, "#voices .pick[aria-checked=false]")
        page.until("all again", f"makers.length === {self.most}")
        page.js("closeSheets(), openTab('songsView')")

    def another_language(self):
        """The words of the second script change with the others."""
        page = self.page
        other = "pl" if self.lang == "en" else "en"
        for lang in (other, self.lang):
            page.js(f"pickLanguage('{lang}')")
            page.until(lang, f"language() === '{lang}'")
            assert page.js("t('eight.your_place') === EIGHT_TEXTS[language()]['eight.your_place'] && el('swapVoices').textContent === t('eight.swap')"), lang

    def lost(self):
        """The second script does not come: everybody can be chosen all the same, and it is asked for again."""
        page = self.page
        page.send("Network.enable")
        page.send("Network.setBlockedURLs", {"urls": ["*/sofa-eight.js"]})
        page.go(self.check.base + "/")
        page.until("the songs", shown("#songs .song"))
        page.until("asked in vain", "refresh().then(() => performance.getEntriesByName(location.origin + '/sofa-eight.js').length > 1)")
        pick_song(page, self.duets[0])
        open_who(page)
        assert page.js("el('whoDetails') === null && chosen.length") == self.most
        page.send("Network.setBlockedURLs", {"urls": []})
        page.until("now it came", "refresh().then(() => el('whoDetails') !== null && document.querySelectorAll('#voices .e-ud').length === chosen.length)")
        page.js("closeSheets()")

    def claiming(self):
        """A phone without a name finds all of tonight's."""
        page = self.page
        page.js("localStorage.clear(), sessionStorage.clear()")
        page.js(f"localStorage.setItem('sofa_lang', '{self.lang}')")
        page.go(self.check.base + "/")
        page.until("the names", "document.querySelectorAll('#joinNames .chip').length === 8")
        self.looks("#joinView", "names")
        assert not page.js("ERRORS"), page.js("ERRORS")

    def run(self, settings_only, is_few):
        page, self.me = self.page, NAMES[self.lang]
        self.screen(WIDTH, HEIGHT)
        self.faults = []
        self.open()
        self.slots = page.js("state.mics.map(mic => mic.mic)")
        self.most = len(self.slots)
        parts = (self.few,) if is_few else (self.table, self.settings) if settings_only else (
            self.table, self.everybody, self.places, self.both_voices, self.queue, self.sung, self.evening, self.people, self.makers, self.another_language,
            self.lost, self.claiming)
        if 4 < self.most < 8:
            self.size = "-gaps"
        for part in parts:
            part()
            print(f"{self.lang}: {part.__name__} works", flush=True)
        assert not page.js("ERRORS"), page.js("ERRORS")
        assert not self.faults, self.faults


def main():
    settings_only = "--settings" in sys.argv and sys.argv.remove("--settings") is None
    is_few = "--few" in sys.argv and sys.argv.remove("--few") is None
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
            Eight(page, Check(args), lang, args.pictures).run(settings_only, is_few)
        except Exception:
            page.picture(os.path.join(args.pictures, f"failed-eight-{lang}.png"))
            print("errors in the page:", page.js("window.ERRORS"), file=sys.stderr)
            raise
        finally:
            page.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
