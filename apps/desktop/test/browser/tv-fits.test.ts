/** The TV without a song: whatever it has to say, nothing lies over anything else and nothing leaves the screen. */
import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, test } from "node:test";
import { type OpenPage, findChromium } from "../../../../packages/sofa/test/browser/chromium.ts";
import { faults } from "../../src/tv/check-boxes.ts";
import { openApp } from "./app-page.ts";

const chromium = findChromium();
/** TV_PICTURES=<folder>: every scene, in both languages. */
const pictures = process.env["TV_PICTURES"];

/** The TVs, a window with its frame on a screen of 1920 × 1080, the app's first size, 4:3 and ultra-wide. */
const SIZES = [[1280, 720], [1920, 1080], [3840, 2160], [1920, 1010], [1420, 860], [1024, 768], [2560, 1080], [3440, 1440]] as const;

const COLORS = ["blue", "red", "green", "yellow"];
const NAMES = ["Kasia", "Maksymilian", "Ola i Tomek", "Wujek Zbyszek"];
const LABELS = ["Blue, taped", "Red", "Receiver 2 · A", "Receiver 2 · B"];
/** From five on: who comes after the four, also with the longest names. */
const MANY_COLORS = [...COLORS, "purple", "orange", "teal", "white"];
const MANY_NAMES = [...NAMES, "Aleksandra-Wiktoria", "Święćżółta", "Maksymilian Aleksander z Nowego Dworu", "Igor"];
const MANY_LABELS = [...LABELS, "Purple", "Orange, taped", "Teal", "White"];
const LONG = "Bohemian Rhapsody (Live Aid 1985, Remastered Extended Anniversary Version)";
const mics = (count: number, isHeld = true) =>
  LABELS.slice(0, count).map((label, i) => ({ mic: i + 1, label, usable: true, speaking: i === 1, holder: isHeld ? { name: NAMES[i] } : null }));
const song = (title: string, artist = "Queen", isDuet = false) => ({ id: title, title, artist, isDuet, voiceNames: [null, null], unavailable: null });
const entry = (id: number, title: string, artist?: string) => ({
  id, song: song(title, artist), guest: null, who: { players: [] }, singers: [],
  named: NAMES.slice(0, 1 + (id % 4)).map((name) => ({ who: { name }, voice: null })),
});
const lanes = (count: number) =>
  NAMES.slice(0, count).map((name, i) => ({ who: { name }, voice: i % 2, voiceName: null, mic: i + 1, from: { name: NAMES[3 - i] }, keeps: false, heard: i === 0 }));
interface Party { queue: { id: number }[]; [part: string]: unknown }
const party = (change: object): Party => ({
  players: COLORS.map((color, i) => ({ id: i + 1, color, active: true, mark: "plain", difficulty: "Medium" })),
  newSongsFor: [], queue: [], requests: [], evening: [], floor: { mics: [], lanes: [], mayStart: false }, leftOver: true,
  stage: { state: "Idle", song: null, loading: null, guest: null, who: { players: [] }, singers: [], canLoad: false }, ...change,
});
const start = (count: number, evening: string[] = []) => party({ evening, floor: { mics: mics(count, evening.length > 0), lanes: [], mayStart: false } });
const between = (count: number, title: string, artist: string, later: number, isDuet = false) => {
  const first = { ...entry(1, title, artist), song: song(title, artist, isDuet) };
  const rest = Array.from({ length: later }, (_, i) => entry(i + 2, i % 2 ? LONG : "Waterloo", i % 2 ? "Queen feat. Everybody Else on the Stage" : "ABBA"));
  return party({ evening: NAMES, queue: [first, ...rest], floor: { mics: mics(count), lanes: lanes(count), mayStart: false } });
};

const many = (now: ReturnType<typeof party>) =>
  ({ ...now, players: MANY_COLORS.map((color, i) => ({ id: i + 1, color, active: true, mark: i % 3 === 2 ? "striped" : "plain", difficulty: "Medium" })) });
const manyMics = (count: number, isHeld = true) =>
  MANY_LABELS.slice(0, count).map((label, i) => ({ mic: i + 1, label, usable: true, speaking: i === 1, holder: isHeld ? { name: MANY_NAMES[i] } : null }));
const startMany = (count: number, evening: string[] = []) => many(party({ evening, floor: { mics: manyMics(count, evening.length > 0), lanes: [], mayStart: false } }));
/** `voices`: "11122", of a duet. `heard`: so many were heard. */
const betweenMany = (count: number, title: string, later: number, { voices = "", heard = 2, parts = ["Mara", "Joe"], extra = 0 } = {}) => {
  const now = between(4, title, "Mara Quill & Joe Tandy", later, !!voices);
  const all = MANY_NAMES.slice(0, count).map((name, i) => ({
    who: { name }, voice: voices ? Number(voices[i]) - 1 : null, voiceName: voices ? parts[Number(voices[i]) - 1] ?? null : null, mic: i + 1,
    from: i === 3 ? { name: MANY_NAMES[0] } : null, keeps: i % 2 === 0, heard: i < heard,
  }));
  const without = Array.from({ length: extra }, (_, i) => ({ who: { name: `Guest ${i + 1}` }, voice: null, voiceName: null, mic: null, from: null, keeps: false, heard: false }));
  const queue = now.queue.map((one) => (one.id === 2 ? { ...one, named: MANY_NAMES.map((name) => ({ who: { name }, voice: null })) } : one));
  return many({ ...now, queue, floor: { mics: manyMics(count), lanes: [...all, ...without], mayStart: false } });
};

const SCENES: Record<string, { party: object; phones: boolean }> = {
  "start, 1 microphone": { party: start(1), phones: true },
  "start, 2 microphones": { party: start(2), phones: true },
  "start, 4 microphones": { party: start(4), phones: true },
  "start, 4 microphones, their singers": { party: start(4, NAMES), phones: true },
  "start, 4 microphones, 14 singers": { party: start(4, [...NAMES, ...Array.from({ length: 10 }, (_, i) => `Guest number ${i + 1}`)]), phones: true },
  "start, 4 microphones, phones off": { party: start(4), phones: false },
  "start, 5 microphones": { party: startMany(5), phones: true },
  "start, 7 microphones, their singers": { party: startMany(7, MANY_NAMES.slice(0, 7)), phones: true },
  "start, 8 microphones, 14 singers": { party: startMany(8, [...MANY_NAMES, ...Array.from({ length: 6 }, (_, i) => `Guest number ${i + 1}`)]), phones: true },
  "between, 5 singers": { party: betweenMany(5, "Copper Sky", 3, { heard: 4 }), phones: true },
  "between, 6 singers, all heard": { party: betweenMany(6, "Copper Sky", 3, { heard: 6 }), phones: true },
  "between, a duet with 7": { party: betweenMany(7, "Two Umbrellas", 3, { voices: "1111122", heard: 5 }), phones: true },
  "between, a duet with 8, five and three, no names": { party: betweenMany(8, "Two Umbrellas", 9, { voices: "11111222", parts: [] }), phones: true },
  "between, long titles, 8 singers and two without": { party: betweenMany(8, LONG, 9, { heard: 0, extra: 2 }), phones: true },
  "between, a short title": { party: between(1, "Waterloo", "ABBA", 0), phones: false },
  "between, a long queue": { party: between(2, "Waterloo", "ABBA", 9, true), phones: true },
  "between, long titles, 4 singers": { party: between(4, LONG, "Queen feat. Everybody Else on the Stage", 9, true), phones: true },
};

describe("the TV without a song", { skip: chromium ? false : "there is no Chromium: give its path in CHROMIUM" }, () => {
  let page: OpenPage;
  let revision = 0;
  before(async () => {
    page = await openApp(chromium!);
    await page.js(`window.faults = ${faults}; 0`);
    if (pictures) mkdirSync(pictures, { recursive: true });
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], "no errors, no warnings of Solid");
  });

  const tell = (event: string, payload: object) => page.js(`tell(${JSON.stringify(event)}, ${JSON.stringify(payload)}); 0`);
  const speak = async (language: string) => {
    await page.js(`answers.app_texts = () => texts(${JSON.stringify(language)}); tell("room-changed", "language"); 0`);
    await page.js("new Promise(done => setTimeout(done, 30))");
  };
  const qr = Array.from({ length: 33 }, (_, y) => Array.from({ length: 33 }, (_, x) => (x * y + x) % 3 === 0));

  for (const [name, scene] of Object.entries(SCENES)) {
    test(name, async () => {
      const wrong: string[] = [];
      for (const language of ["en", "pl"]) {
        await speak(language);
        await tell("songbook-changed", { status: { isRunning: scene.phones }, urls: [], qr: scene.phones ? qr : null, url: scene.phones ? "http://198.51.100.146:47470" : null });
        await tell("party-changed", { ...scene.party, revision: ++revision });
        for (const isEnabled of [false, true]) {
          await tell("music-changed", { isEnabled, song: isEnabled ? song(LONG, "Queen feat. Everybody Else on the Stage") : null });
          for (const [width, height] of SIZES) {
            await page.size(width, height);
            for (const fault of await page.js<string[]>("faults()")) wrong.push(`${width} × ${height}, ${language}, music ${isEnabled ? "on" : "off"}: ${fault}`);
            const hidden = await page.js<string>(`[...document.querySelectorAll(".tv, .tv *")].filter(one => /auto|scroll/.test(getComputedStyle(one).overflowY) && one.scrollHeight > one.clientHeight + 1).map(one => one.className).join()`);
            if (hidden) wrong.push(`${width} × ${height}, ${language}: not all of ${hidden} is seen`);
          }
        }
        if (pictures) {
          await page.size(1920, 1010);
          writeFileSync(join(pictures, `${language}-${name.replaceAll(/[^a-z0-9]+/g, "-")}.png`), await page.picture());
        }
      }
      assert.deepEqual(wrong, []);
    });
  }

  /** The pages themselves at every size are in packages/sofa/test/browser/songs-place.test.ts; here they stand between the row and the foot. */
  describe("Songs", () => {
    const TITLES = ["Waterloo", LONG, "Zanim zgaśnie ostatnia lampa na Piotrkowskiej", "Two Umbrellas"];
    const rows = Array.from({ length: 671 }, (_, i) => ({
      id: `s${i}`, sourceId: "home", title: `${TITLES[i % 4]} ${i}`, artist: i % 3 ? "ABBA" : "Queen feat. Everybody Else on the Stage", year: 1970 + (i % 50), language: "English", genre: "Pop",
      tags: null, edition: null, creator: null, bpm: 240, stars: null, isDuet: i % 5 === 0, isDraft: i % 7 === 0, hasAudio: true, hasVideo: false, hasYoutube: false, chart: `${i}.txt`,
    }));
    const text = `${Array.from({ length: 200 }, (_, i) => `: ${i * 4} 3 5  word${i % 6 === 5 ? `\n- ${i * 4 + 3}` : ""}`).join("\n")}\nE\n`;
    const details = {
      voice1: null, voice2: null, comment: "Recorded twice", usdbId: 12345, usdbViews: 6789, youtubeId: "abcdefghijk", hasPicture: false, chorusSec: 62, text, textError: null, gapMs: 100, videoGapSec: null,
      startSec: null, endMs: null, notes: { singingEndsSec: 214, phrases: 46, notes: 318, goldenShare: 0.07, rapNotes: 0, freestyleNotes: 4, lowest: "A2", highest: "E4" },
      files: [{ kind: "Audio", name: "a song with a long name.mp3", exists: true }, { kind: "Video", name: "video.mp4", exists: false }], problems: ["The video is not there."],
    };
    const answers = {
      songs: { revision: 2, rows }, sources: [{ id: "home", label: "karaoke songs", path: "/songs", enabled: true, available: true }],
      marks: rows.slice(0, 40).map(({ id }, i) => ({ songId: id, favourite: i % 2 === 0, broken: i % 4 === 1, blacklisted: i % 6 === 2, note: i % 4 === 1 ? "the words come too late" : "" })),
      song_numbers: { plays: { s0: 9, s1: 1 }, ratings: { s0: { count: 8, liked: 4.7, accuracy: 4.4 } } },
      query_songs: { revision: 2, order: rows.map((_, i) => i), total: rows.length, filters: {
        ratings: ["Favourites", "Duets", "Broken", "Blacklisted"].map((value) => ({ value, count: 12 })), ratingTotal: 671, languages: ["English", "Polski", "Español"].map((value) => ({ value, count: 200 })), languageTotal: 671,
        genres: ["Pop", "Rock", "Disco"].map((value) => ({ value, count: 200 })), genreTotal: 671, decades: [1950, 1960, 1970, 1980, 1990, 2000, 2010, 2020].map((value) => ({ value, count: 80 })), decadeTotal: 671, tags: [{ value: "Draft", count: 90 }], tagTotal: 671, sources: [{ value: "home", count: 671 }], sourceTotal: 671,
      } },
    };
    const press = (selector: string) => page.js(`document.querySelector(${JSON.stringify(selector)}).click(); new Promise(done => setTimeout(done, 60))`);
    const scenes: Record<string, () => Promise<unknown>> = {
      "the list": async () => {},
      "a queued song opened": () => press(".ukp-track"),
      "filter and sort": () => press('[data-do="filter"]'),
      "one song": () => press('[data-song="s1"]'),
      "its numbers": async () => (await press('[data-song="s0"]'), await press('[data-tab="numbers"]')),
      "its file": async () => (await press('[data-song="s1"]'), await press('[data-tab="file"]')),
      "filters that are on": async () => {
        await press('[data-do="filter"]');
        await press('.ukp-filters [data-do="clear-all"]');
        for (const value of ["Duets", "English", "Rock", "1980", "Draft"]) await press(`.ukp-filter-rows [data-value="${value}"]`);
        await press('[data-do="show"]');
      },
    };
    before(async () => {
      await page.js(`Object.assign(answers, ${JSON.stringify(answers)}, { song_details: ({ songId }) => ({ ...${JSON.stringify(details)}, song: answers.songs.rows.find(one => one.id === songId) }) });
        tell("library-changed", null); new Promise(done => setTimeout(done, 200))`);
    });
    for (const [name, act] of Object.entries(scenes)) {
      test(name, async () => {
        const wrong: string[] = [];
        for (const language of ["en", "pl"]) {
          await page.size(1920, 1080);
          await speak(language);
          await tell("party-changed", { ...between(4, "Waterloo", "ABBA", 9, true), revision: ++revision });
          await press('.places [data-view="songs"]');
          assert.ok((await page.js<number>('document.querySelectorAll(".ukp-song").length')) < 40, "671 songs, but only the rows that are seen");
          await act();
          for (const [width, height] of SIZES) {
            await page.size(width, height);
            await page.js("new Promise(done => setTimeout(done, 40))");
            for (const fault of await page.js<string[]>("faults()")) wrong.push(`${width} × ${height}, ${language}: ${fault}`);
          }
          await page.size(1920, 1080);
          if (pictures) writeFileSync(join(pictures, `${language}-songs-${name.replaceAll(/[^a-z0-9]+/g, "-")}.png`), await page.picture());
          // One step back, out of the song or the filters, and to Sing
          for (let i = 0; i < 3; i++) await page.key("Escape");
        }
        assert.deepEqual(wrong, []);
      });
    }

    test("the music's line stands still from page to page, also with a title too long for it", async () => {
      const wrong: string[] = [];
      const parts = () => page.js<string>(`[...document.querySelectorAll(".foot-music > *")].map(part => { const box = part.getBoundingClientRect(); return [box.x, box.width].map(Math.round).join(" "); }).join(", ")`);
      await tell("music-changed", { isEnabled: true, song: song(LONG, "Queen feat. Everybody Else on the Stage") });
      for (const language of ["en", "pl"]) {
        await speak(language);
        for (const [state, now] of Object.entries({ start: start(4), between: between(4, "Waterloo", "ABBA", 9, true) })) {
          await tell("party-changed", { ...now, revision: ++revision });
          for (const [width, height] of SIZES) {
            await page.size(width, height);
            await press('.places [data-view="sing"]');
            const before = await parts();
            assert.equal(before.split(",").length, 4, "the title and Another one are there");
            for (const place of ["songs", "sessions", "workshop", "settings"]) {
              await press(`.places [data-view="${place}"]`);
              const there = await parts();
              if (there !== before) wrong.push(`${state}, ${language}, ${width} × ${height}, ${place}: ${there}, on Sing ${before}`);
            }
          }
        }
      }
      assert.deepEqual(wrong, []);
    });

    test("the music's title has all the room that is free in the foot, and keeps the code's room between the songs", async () => {
      await tell("music-changed", { isEnabled: true, song: song("Seven Bicycles", "Nora Fields") });
      await speak("en");
      await press('.places [data-view="sing"]');
      /** What is cut off the title, and the empty room after the music and inside the buttons at the right. */
      const foot = () => page.js<{ cut: number; free: number; code: number }>(`(() => {
        const title = document.querySelector(".foot-song"), own = document.querySelector(".foot-own"), end = own.closest(".foot-end");
        const music = document.querySelector(".foot-music"), gap = parseFloat(getComputedStyle(document.querySelector(".foot")).columnGap);
        const inside = own.getBoundingClientRect().width - [...own.children].reduce((sum, one) => sum + one.getBoundingClientRect().width, 0) - parseFloat(getComputedStyle(own).columnGap) * (own.children.length - 1);
        return { cut: title.scrollWidth - title.clientWidth, free: end.getBoundingClientRect().left - music.getBoundingClientRect().right - gap + inside, code: Math.round(own.getBoundingClientRect().width / parseFloat(getComputedStyle(own).fontSize) * 10) / 10 };
      })()`);
      await tell("party-changed", { ...start(4), revision: ++revision });
      for (const [width, height] of SIZES) {
        await page.size(width, height);
        const found = await foot();
        assert.ok(found.cut <= 0 || found.free < 1, `start, ${width} × ${height}: ${found.cut}px cut, ${found.free}px free`);
      }
      await page.size(1920, 1080);
      if (pictures) writeFileSync(join(pictures, "foot-start.png"), await page.picture());
      await tell("music-changed", { isEnabled: true, song: song("Sun", "Ola") });
      await press('.places [data-view="sing"]');
      assert.equal((await foot()).cut, 0, "a short title is whole on a full screen");
      await tell("party-changed", { ...between(4, "Waterloo", "ABBA", 9, true), revision: ++revision });
      assert.ok((await foot()).code >= 15.5, "the code's room");
    });

    test("a message above the foot is whole, also with details and buttons", async () => {
      const wrong: string[] = [];
      await page.size(1920, 1080);
      await press('.places [data-view="songs"]');
      // The words of an engine's error and the buttons come from the app itself: here only what they take
      const parts = {
        plain: "", details: '<details class="toast-details"><summary>Details</summary><pre>500</pre></details>',
        buttons: '<div class="row-of-buttons wrap"><button type="button" class="button">Open</button></div>',
      };
      for (const [name, html] of Object.entries(parts)) {
        await tell("notice", { kind: "Info", title: { key: null, args: [], after: "", text: `The song engine could not do this: ${name}` }, detail: { key: null, args: [], after: "", text: "Try again; if it happens again, the details below help whoever looks into it." }, duringSong: false });
        await page.js("new Promise(done => setTimeout(done, 60))");
        await page.js(`document.querySelector(".toast > div").insertAdjacentHTML("beforeend", ${JSON.stringify(html)}); 0`);
        for (const [width, height] of SIZES) {
          await page.size(width, height);
          await page.js("new Promise(done => setTimeout(done, 40))");
          const fault = await page.js<string>(`(() => {
            const strip = document.querySelector(".toasts"), box = strip.getBoundingClientRect();
            const found = strip.scrollHeight > strip.clientHeight ? [strip.scrollHeight - strip.clientHeight + " px cut off"] : [];
            if (document.querySelector(".place").getBoundingClientRect().bottom > box.top) found.push("over the page");
            if (document.querySelector(".foot").getBoundingClientRect().top < box.bottom) found.push("over the foot");
            return found.join();
          })()`);
          if (fault) wrong.push(`${name}, ${width} × ${height}: ${fault}`);
        }
        await page.js('document.querySelector(".toast .icon-button").click(); new Promise(done => setTimeout(done, 40))');
      }
      assert.deepEqual(wrong, []);
    });
  });
});
