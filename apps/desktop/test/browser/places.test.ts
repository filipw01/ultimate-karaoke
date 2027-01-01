/** Singing sessions and the Workshop in the app's own page, with the row and the foot around them: nothing is cut off at any size, and the keys reach everything. */
import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, beforeEach, describe, test } from "node:test";
import { type OpenPage, findChromium } from "../../../../packages/sofa/test/browser/chromium.ts";
import { faults } from "../../src/tv/check-boxes.ts";
import { FakeSessions, evening as sing } from "../../../../packages/sofa/demo/fake-sessions.ts";
import { openApp } from "./app-page.ts";

const chromium = findChromium();
/** PLACES_PICTURES=<folder>: every scene, in both languages. */
const pictures = process.env["PLACES_PICTURES"];
const SIZES = [[1280, 720], [1920, 1080], [3840, 2160], [1920, 1010], [1420, 860], [1024, 768], [2560, 1080], [3440, 1440]] as const;

const STEPS = ["download", "separate", "lyrics", "tempo", "pitch", "align", "notes", "write"];
/** `at`: the step it is at, or failed at. */
const item = (id: string, artist: string, title: string, state: string, at = 8, more: object = {}) => ({
  id, filename: `${title}.mp3`, added: Number(id.replace(/\D/g, "")), state, artist, title, alignment: null, song_path: null, library_chart: null, autosave_error: null, lyrics_match: null,
  steps: STEPS.map((step, i) => ({ step, state: i < at ? "done" : i > at ? "waiting" : state === "failed" ? "failed" : "running", settings: {}, seconds: i < at ? 20 : null, log: [], reused: false })),
  progress: state === "lyrics" ? { step: STEPS[at], percent: 60 } : null, ...more,
});
const failed = (id: string, artist: string, title: string, at: number, error: string, reason: string | null = null) => item(id, artist, title, "failed", at, { error, reason });
const REFUSED = failed("s2", "Glass Orchard", "Copper Sky", 0, "Sign in to confirm you’re not a bot", "bot");
const BUSY = [
  item("s1", "Poranny Autobus", "Zielone światło dla spóźnionych", "lyrics", 4),
  REFUSED,
  failed("s3", "Saint Avenue", "Red Balcony", 0, "Sign in to confirm your age", "age"),
  failed("s4", "Kwartet Żółć", "Kołysanka z trzeciego piętra", 2, "No matching lyrics"),
  item("s5", "Stary Port", "Harbour Lights Again", "waiting", 0),
  item("s6", "Mara Quill & Joe Tandy", "Two Umbrellas", "ready"),
];
const MANY = Array.from({ length: 5 }, (_, n) => BUSY.map((one, i) => ({ ...one, id: `m${n * 10 + i}`, title: n ? one.title : `${one.title} (wersja akustyczna z koncertu w Nowym Dworze Mazowieckim)` }))).flat();

const CHART = `#TITLE:Two Umbrellas\n#ARTIST:Mara Quill & Joe Tandy\n#BPM:300\n#GAP:1000\n: 0 4 60 Rain \n: 6 4 62 falls \n- 12\n* 14 6 64 down\nE`;

const fake = new FakeSessions();
const evening = (id: number, songs: number, endedAtUtc: string | null = `2026-12-${10 + id}T23:35:00Z`) => ({ id, name: null, startedAtUtc: `2026-12-${10 + id}T18:50:00Z`, endedAtUtc, songs });

describe("the places, in the app's page", { skip: chromium ? false : "there is no Chromium: give its path in CHROMIUM" }, () => {
  let page: OpenPage;
  let revision = 0;
  before(async () => {
    page = await openApp(chromium!);
    await page.js(`window.faults = ${faults};
      window.lacks = {}; window.songNeeds = []; window.asked = []; window.queue = { items: [], paused: false };
      for (const command of ["end_the_evening", "remove_session", "remove_singer", "start_engine", "stop_engine", "open_engine_log", "ask_youtube_now", "set_engine_in_use"]) answers[command] = () => (asked.push(command), null);
      window.fetch = async (address, init = {}) => {
        const path = new URL(address).pathname.replace("/api", "");
        const body = init.body ? JSON.parse(init.body) : undefined;
        if (init.method && init.method !== "GET" && !body?.dry_run) asked.push(init.method + " " + path);
        const answer = path === "/processing-queue" ? queue
          : path === "/setup/status" ? { ffmpeg: true, demucs: true, whisperx: true, wav2vec2: true, aligner: true, pitch: true, notes: true, missing_packages: [], ...lacks }
          : path === "/setup/downloads" ? { downloads: songNeeds }
          : path.startsWith("/editor-data/") ? { success: true, session_id: "s6", bpm: 300, gap_ms: 1000, beat_phase_ms: 0, audio_duration: 60, syllable_timings: [], ultrastar_content: ${JSON.stringify(CHART)}, vocal_url: "", has_vocals: true, has_original: false, has_edits: false, edit_count: 0, last_saved: null, cleanup_segments: [] }
          : path.startsWith("/song-output/") ? { path: null, saving: false, error: null, video_status: null, include_video: true, video_url: "", video_gap: 0 }
          : body?.dry_run ? { rerun: ["download", "separate", "lyrics", "tempo", "pitch", "align", "notes", "write"], reused: [], settings: {} }
          : { queued: [], refused: [] };
        return new Response(JSON.stringify(answer), { headers: { "content-type": "application/json" } });
      };
      tell("music-changed", { isEnabled: true, song: { id: "1", title: "Waterloo", artist: "ABBA" } }); 0`);
    if (pictures) mkdirSync(pictures, { recursive: true });
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], "no errors, no warnings of Solid");
  });
  beforeEach(async () => {
    await page.size(1920, 1080);
    await speak("en");
    await page.js("asked.length = 0; 0");
  });

  const wait = (ms = 60) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const tell = (event: string, payload: unknown) => page.js(`tell(${JSON.stringify(event)}, ${JSON.stringify(payload)}); 0`);
  const count = (selector: string) => page.js<number>(`document.querySelectorAll(${JSON.stringify(selector)}).length`);
  const text = (selector: string) => page.js<string>(`document.querySelector(${JSON.stringify(selector)})?.textContent ?? ""`);
  const focused = () => page.js<string>(`document.activeElement.dataset.do ?? document.activeElement.dataset.view ?? document.activeElement.tagName`);
  const press = async (selector: string) => {
    await page.js(`document.querySelector(${JSON.stringify(selector)})?.scrollIntoView({ block: "center" })`);
    await page.click(selector);
    await wait();
  };
  const goTo = (place: string) => press(`.places [data-view="${place}"]`);
  async function speak(language: string) {
    await page.js(`answers.app_texts = () => texts(${JSON.stringify(language)}); tell("room-changed", "language"); 0`);
    await wait(30);
  }
  const party = (evening: string[], change: object = {}) => tell("party-changed", {
    revision: ++revision, evening, leftOver: evening.length > 0, players: [], newSongsFor: [], queue: [], requests: [], floor: { mics: [], lanes: [], mayStart: false },
    stage: { state: "Idle", song: null, loading: null, guest: null, who: { players: [] }, singers: [], canLoad: false }, ...change,
  });

  /** In both languages at every size. */
  async function fits(name: string, act: () => Promise<void>, root = ".shell") {
    const wrong: string[] = [];
    for (const language of ["en", "pl"]) {
      await page.size(1920, 1080);
      await speak(language);
      await act();
      for (const [width, height] of SIZES) {
        await page.size(width, height);
        for (const fault of await page.js<string[]>(`faults(${JSON.stringify(root)})`)) wrong.push(`${width} × ${height}, ${language}: ${fault}`);
      }
      await page.size(1920, 1080);
      if (pictures) writeFileSync(join(pictures, `${language}-${name}.png`), await page.picture());
    }
    assert.deepEqual(wrong, []);
  }

  describe("the Workshop", () => {
    before(async () => {
      await tell("engine-changed", { state: "Ready", pid: 1, port: 1, version: "1", attached: false, byHand: false, canSwitchPriority: true, memoryMb: 4100, makesRoom: false, error: null });
      await goTo("workshop");
    });
    const fill = async (items: object[], line: object = { waitSec: null, sessions: [], songs: [], orders: [] }) => {
      await page.js(`queue = ${JSON.stringify({ items, paused: false })}; 0`);
      await tell("youtube-line-changed", line);
      await page.js(`new Promise((done, failed) => {
        const end = Date.now() + 5000;
        const look = () => document.querySelectorAll("[data-job]").length === ${items.length} ? done() : Date.now() > end ? failed(new Error("the queue: " + document.querySelectorAll("[data-job]").length)) : setTimeout(look, 30);
        look(); })`);
    };
    const LINE = { waitSec: 600, sessions: ["s2"], songs: [], orders: [{ session: "s1", by: "Kuba", remainingSec: null }] };

    test("its list fits", () => fits("workshop", () => fill(BUSY, LINE)));
    test("a long list fits", () => fits("workshop-many", () => fill(MANY)));
    test("an empty one fits", () => fits("workshop-empty", () => fill([])));

    test("a song YouTube refused waits, and is not among those that need somebody", async () => {
      await fill(BUSY, LINE);
      assert.equal(await count('[data-jobs="running"] [data-job="s2"] .wait'), 1);
      assert.match(await text('[data-job="s2"] .wait'), /by itself at \d\d:\d\d\.$/);
      assert.equal(await count('[data-jobs="attention"] [data-job]'), 2);
      await press('[data-do="ask-now"]');
      assert.deepEqual(await page.js("asked"), ["ask_youtube_now"]);
      assert.equal(await page.js(`document.querySelector('[data-do="ask-now"]').disabled`), true, "not twice in a minute");
      assert.match(await text('[data-job="s1"] .ukc-detail'), /from a phone: Kuba/);
      await tell("youtube-line-changed", { ...LINE, waitSec: null });
      await wait();
      assert.equal(await count('[data-jobs="queued"] [data-job="s2"]'), 1, "while it is asked it has not failed either");
    });

    test("fixing a song: in the right half, and again closed by Esc", async () => {
      await fits("workshop-fix", async () => {
        await fill(BUSY);
        await page.key("Escape");
        await goTo("workshop");
        await press('[data-job="s3"] [data-do="fix"]');
        await wait(300);
      });
      await fits("workshop-fix-settings", () => page.js(`document.querySelector(".fix-songs details").open = true; document.querySelector(".fix-songs .plan").scrollIntoView(); 0`));
      assert.equal(await count("dialog[open]"), 0);
      assert.equal(await count(".ukc-side .fix-songs"), 1);
      assert.equal(await count(".fix-songs [data-step]"), 16);
      await page.key("Escape");
      await wait();
      assert.equal(await count(".fix-songs"), 0);
      assert.equal(await count(".workshop-list"), 1, "still in the Workshop");
    });

    test("a song is queued again", async () => {
      await fill(BUSY);
      await press('[data-job="s4"] [data-do="fix"]');
      await wait(300);
      await press('.fix-songs [data-do="retry"]');
      await wait(200);
      assert.deepEqual((await page.js<string[]>("asked")).filter((one) => one.startsWith("POST")).length, 1);
      assert.equal(await count(".fix-songs"), 0);
    });

    test("a song whose chart came from USDB says so, and by how much it was moved", async () => {
      const made = (id: string, shift_ms: number) => {
        const one = item(id, "Mara Quill", "Two Umbrellas", "ready");
        return { ...one, steps: one.steps.map((step, i) => (i < 2 ? step : i === 2 ? { ...step, usdb: { id: 7, shift_ms } } : { ...step, state: "skipped", seconds: null })) };
      };
      await fits("workshop-usdb", () => fill([...BUSY, made("s7", 1400), made("s8", 0)]));
      await speak("en");
      assert.match(await text('[data-job="s7"] .ukc-detail'), /Done · Chart from USDB, moved by 1.4 s$/);
      assert.match(await text('[data-job="s8"] .ukc-detail'), /Done · Chart from USDB$/);
    });

    test("the engine is stopped and its log opened from its line", async () => {
      await press('[data-do="engine-log"]');
      await press('[data-do="stop-engine"]');
      assert.deepEqual(await page.js("asked"), ["open_engine_log", "stop_engine"]);
    });

    test("the engine has died: its button is in view, however long the error", async () => {
      const status = { pid: null, port: null, version: null, attached: false, byHand: false, canSwitchPriority: true, memoryMb: null, makesRoom: false };
      const error = [...Array.from({ length: 40 }, (_, n) => `[13:41:55] INFO ultrastar | ffmpeg version 9.0.2 --enable-part-${n}`), "RuntimeError: " + "the last line is long as well ".repeat(12)].join("\n");
      await fill([BUSY[4]!]);
      await tell("engine-changed", { ...status, state: "Failed", error });
      await fits("workshop-died", async () => {});
      for (const [width, height] of SIZES) {
        await page.size(width, height);
        const inView = await page.js<boolean>(`(() => {
          const [button, card] = ['[data-do="start-engine"]', ".ukc-lines"].map(one => document.querySelector(one).getBoundingClientRect());
          return button.width > 0 && button.bottom <= card.bottom && card.bottom <= document.querySelector(".place").getBoundingClientRect().bottom + 1;
        })()`);
        assert.ok(inView, `${width} × ${height}`);
      }
      await speak("en");
      assert.match(await text('[data-line="engine"] .ukc-detail'), /RuntimeError/);
      assert.match(await text('[data-jobs="running"] .ukc-detail'), /stopped with an error/);
      await tell("engine-changed", { ...status, state: "Failed", error: 'Traceback\nINFO:     127.0.0.1:40858 - "GET /api/processing-queue HTTP/1.1" 200 OK' });
      await wait();
      assert.equal(await text('[data-line="engine"] .ukc-detail'), "It stopped with an error", "what has nothing to do with it is not shown");
      await press('[data-do="start-engine"]');
      assert.deepEqual(await page.js("asked"), ["start_engine"]);
      await tell("engine-changed", { ...status, state: "Ready", pid: 1, port: 1, version: "1", memoryMb: 4100, error: null });
    });

    test("the arrows reach the songs and the ways to a new one", async () => {
      await fill(BUSY);
      await page.js(`document.querySelector('[data-do="add"]').focus(); 0`);
      await page.key("ArrowRight");
      assert.equal(await focused(), "own");
      await page.key("ArrowDown");
      assert.equal(await focused(), "table");
    });

    test("light: its cards only", async () => {
      const colour = (selector: string) => page.js<string>(`getComputedStyle(document.querySelector(${JSON.stringify(selector)})).backgroundColor`);
      assert.equal(await colour(".ukc-jobs"), "rgb(246, 244, 252)");
      assert.equal(await colour(".workshop-place"), "rgba(0, 0, 0, 0)");
    });
  });

  describe("the note editor", () => {
    before(async () => {
      await tell("engine-changed", { state: "Ready", pid: 1, port: 1, version: "1", attached: false, byHand: false, canSwitchPriority: true, memoryMb: 4100, makesRoom: false, error: null });
    });
    const box = (selector: string) => page.js<number[]>(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom].map(Math.round); })()`);
    const seen = (selector: string) => page.js<boolean>(`[...document.querySelectorAll(${JSON.stringify(selector)})].some((one) => one.getClientRects().length > 0)`);
    const shownPanels = () => Promise.all([".uke-preview", ".uke-inspector"].map(seen));
    const open = async () => {
      await page.js(`queue = ${JSON.stringify({ items: BUSY, paused: false })}; window.kept = {}; 0`);
      await page.js(`Object.assign(answers, { editor_setting: ({ key }) => kept[key] ?? null, save_editor_setting: ({ key, value }) => ((kept[key] = value), null), set_unsaved_work: null, editor_close: null, editor_listen: null, editor_send: null, core_now_ms: () => performance.now(), editor_open: { durationMs: 60000 }, editor_peaks: () => new Float32Array([1, 0.5]).buffer }); 0`);
      await goTo("workshop");
      await tell("youtube-line-changed", { waitSec: null, sessions: [], songs: [], orders: [] });
      await wait(400);
      await press('[data-job="s6"] [data-do="edit"]');
      await wait(500);
      assert.equal(await count(".uk-editor canvas") > 0, true, "the song is open");
    };
    const close = async () => {
      await page.js(`document.querySelector(".uke-toolbar .uke-tool").click(); 0`);
      await wait(300);
    };

    test("it has the whole window, and closing it brings the row and the foot back", async () => {
      await open();
      for (const [width, height] of SIZES) {
        await page.size(width, height);
        assert.deepEqual(await box(".uk-editor"), [0, 0, width, height]);
      }
      assert.deepEqual([await seen(".places"), await seen(".shell > .foot")], [false, false]);
      // Neither the keyboard nor the keys of the app lead out
      for (let i = 0; i < 40; i++) {
        await page.key("Tab");
        assert.equal(await page.js(`!!document.activeElement.closest(".places, .shell > .foot")`), false);
      }
      await page.js(`document.querySelector(".uke-roll canvas").focus(); 0`);
      for (let i = 0; i < 4; i++) await page.key("Escape");
      assert.equal(await seen(".uk-editor"), true, "Esc does not leave it");
      await close();
      assert.deepEqual([await count(".uk-editor"), await seen(".places"), await seen(".shell > .foot"), await seen("[data-job]")], [0, true, true, true]);
    });

    test("it is dark also where the Workshop's cards are light, which they are again behind it", async () => {
      const scheme = (selector: string) => page.js<string>(`getComputedStyle(document.querySelector(${JSON.stringify(selector)})).colorScheme`);
      const ground = () => page.js<number[]>(`[...document.querySelector(".uke-roll canvas").getContext("2d").getImageData(300, 200, 1, 1).data].slice(0, 3)`);
      await open();
      assert.deepEqual([await scheme(".uk-editor"), await scheme(".workshop-windows"), await scheme(".uke-inspector")], ["dark", "dark", "dark"]);
      const colours = await ground();
      assert.ok(colours.every((part) => part < 90), `the notes' ground is dark: ${colours}`);
      await close();
      assert.deepEqual([await scheme(".workshop-place"), await scheme(".workshop-windows")], ["light", "light"]);
    });

    test("the preview and the inspector open at the side; what is closed leaves its room to the notes", async () => {
      await open();
      const width = async () => (await box(".uke-roll")).reduce((_, right, i, [left]) => (i === 2 ? right - left! : _), 0);
      assert.deepEqual(await shownPanels(), [false, true], "at first the preview is closed");
      const first = await width();
      await press('.uke-toolbar [aria-label="Inspector"]');
      assert.deepEqual(await shownPanels(), [false, false]);
      assert.ok((await width()) > first * 1.15);
      await press('.uke-toolbar [aria-label="Preview"]');
      await wait(200);
      assert.deepEqual(await shownPanels(), [true, false]);
      const [[, rollTop, rollRight], [left, top, right, bottom]] = [await box(".uke-roll"), await box(".uke-preview")] as [number[], number[]];
      assert.ok(left! >= rollRight! && top! < rollTop! && bottom! > rollTop!, "beside the notes and the row of controls, not above them");
      assert.ok(Math.abs((right! - left!) / (bottom! - top!) - 16 / 9) < 0.03);
      const colors = () => page.js<number>(`(() => { const c = document.querySelector(".uke-preview canvas"); const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; const all = new Set(); for (let i = 0; i < d.length; i += 4) all.add(d[i] << 16 | d[i + 1] << 8 | d[i + 2]); return all.size; })()`);
      assert.ok((await colors()) > 100, "the game is drawn");
      assert.equal(await page.js(`kept["editor.panels"]`), '{"preview":true,"inspector":false}', "kept for the next song");
      await close();
    });

    test("the preview asks for the song's own video by the song, then for the engine's copy, and never by a path", async () => {
      await open();
      await page.js(`window.films = []; (() => {
        const { set, get } = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "src");
        Object.defineProperty(HTMLMediaElement.prototype, "src", { configurable: true, get, set(address) { films.push(address); set.call(this, address); } });
      })(); 0`);
      await press('.uke-toolbar [aria-label="Preview"]');
      await wait(500);
      const [own, engines, ...more] = await page.js<string[]>("films");
      assert.match(own!, /^picture:\/\/localhost\/video\/[^/]+$/);
      assert.equal(engines, "http://127.0.0.1:1/api/download-video/s6");
      assert.deepEqual(more, []);
      await close();
    });

    test("with both it fits", async () => {
      await open();
      await press('.uke-toolbar [aria-label="Preview"]');
      await fits("editor", async () => void (await wait(300)));
      await close();
    });
  });

  describe("All songs, to edit", () => {
    const NAMES = [["ABBA", "Waterloo"], ["Kwartet Żółć", "Kołysanka z trzeciego piętra dla wszystkich, którzy jeszcze nie śpią (wersja akustyczna)"], ["Queen", "Bohemian Rhapsody"], ["Stary Port", "Harbour Lights Again"]] as const;
    const rows = Array.from({ length: 300 }, (_, n) => ({
      id: `song${n}`, sourceId: "local", title: NAMES[n % 4]![1], artist: NAMES[n % 4]![0], year: 1970 + (n % 50), language: "English", genre: "Pop", tags: null, edition: "Party Hits", creator: "someone",
      bpm: 120, stars: null, isDuet: n % 7 === 0, isDraft: n % 5 === 0, hasAudio: true, hasVideo: n % 2 === 0, hasYoutube: false, chart: `/songs/${n}/song.txt`, creatorSession: null,
    }));
    before(async () => {
      await page.js(`answers.sources = [{ id: "local", label: "Songs", path: "/songs", enabled: true, available: true, songs: 300 }];
        answers.songs = { revision: 2, rows: ${JSON.stringify(rows)} };
        const none = answers.query_songs;
        answers.query_songs = ({ query }) => (window.lastQuery = query, { ...none, revision: 2, total: 300, drafts: 60, order: Array.from({ length: 300 }, (_, n) => n).filter(n => !query.search.startsWith("nothing") && (query.creator !== "Drafts" || n % 5 === 0)) });
        queue = ${JSON.stringify({ items: BUSY, paused: false })}; 0`);
      await tell("library-changed", null);
      await page.key("Escape");
      await goTo("workshop");
      await press('[data-do="table"]');
      await wait(200);
    });
    const chosen = () => count('.song-row[aria-selected="true"]');
    const enabled = (action: string) => page.js<boolean>(`!document.querySelector('.ukp-actions [data-do="${action}"]').disabled`);

    const COLUMNS = ["Artist", "Plays", "Ratings", "Liked", "Accuracy", "Year", "Language", "Genre", "Tags", "Edition", "Creator", "Bpm", "Rating", "Source", "Media"];
    const columns = async (shown: string[]) => {
      await page.js(`answers.app_info = { ...answers.app_info, settings: { ...answers.app_info.settings, columns: ${JSON.stringify(shown)} } }; 0`);
      await tell("room-changed", "room_effects");
      await wait();
    };
    test("it fits, with all columns and with few", async () => {
      await fits("table-all", () => columns(COLUMNS));
      await fits("table", () => columns(["Artist", "Language", "Year", "Plays", "Media"]));
    });
    test("light: every text of its card is dark", async () => {
      const light = await page.js<string[]>(`[...document.querySelectorAll(".ukp-table [role=columnheader], .ukp-table [role=gridcell], .ukp-table .status-cell")].filter(el => el.offsetParent && /^rgba?\\((2\\d\\d, ){2}/.test(getComputedStyle(el).color)).map(el => el.className + el.textContent)`);
      assert.deepEqual(light, []);
    });
    test("its filters fit", async () => {
      await fits("table-filters", async () => {
        if (!(await count(".ukp-filter-place"))) await press('.ukp-edit [data-do="filter"]');
      });
      await press('.ukp-edit [data-do="filter"]');
      assert.equal(await count(".ukp-filter-place"), 0);
    });
    test("only the songs that are seen are in the page", async () => {
      const drawn = await count(".ukp-rows .song-row");
      assert.ok(drawn > 5 && drawn < 60, `${drawn} rows`);
    });
    test("one song can be edited, several made again", async () => {
      await press(".song-row:nth-child(3) [data-field=Artist]");
      assert.deepEqual([await chosen(), await enabled("edit")], [1, true]);
      await press(".song-row:nth-child(4) .ukp-check");
      assert.deepEqual([await chosen(), await enabled("edit")], [2, false], "a tick adds one");
      await press(".song-row:nth-child(4) .ukp-check");
      assert.equal(await chosen(), 1);
    });
    test("the kinds and the search ask the library", async () => {
      await press('[data-shown="drafts"]');
      await wait(100);
      assert.equal(await page.js("lastQuery.creator"), "Drafts");
      assert.equal(await page.js(`document.querySelector("[role=grid]").getAttribute("aria-rowcount")`), "60");
      await press('[data-shown="all"]');
      await page.js(`{ const field = document.querySelector('.ukp-edit input[type="search"]'); field.value = "nothing"; field.dispatchEvent(new Event("input", { bubbles: true })); field.focus(); } 0`);
      await wait(150);
      assert.equal(await count(".ukp-none"), 1);
      await page.key("Escape");
      await wait(150);
      assert.equal(await page.js("lastQuery.search"), "");
      assert.equal(await count(".ukp-edit .song-row") > 5, true, "the first Esc only clears the search");
    });
    test("the arrows go through the songs", async () => {
      await page.js(`document.querySelector('.ukp-edit input[type="search"]').focus(); 0`);
      await page.key("ArrowDown");
      await page.key("ArrowDown");
      assert.equal(await page.js("document.activeElement.role ?? document.activeElement.getAttribute('role')"), "grid");
      assert.equal(await chosen(), 1);
    });
    test("Right shows the columns that do not fit", async () => {
      await columns(COLUMNS);
      await page.js(`document.querySelector(".ukp-grid").focus(); 0`);
      await page.key("ArrowRight");
      assert.ok(await page.js<number>(`document.querySelector(".ukp-grid").scrollLeft`) > 100);
      await page.key("ArrowLeft");
      assert.equal(await page.js(`document.querySelector(".ukp-grid").scrollLeft`), 0);
    });
    test("Esc goes back to the Workshop's page", async () => {
      await page.key("Escape");
      await wait(100);
      assert.equal(await page.js(`document.querySelector(".workshop-list").offsetParent !== null`), true);
    });
  });

  describe("the windows that bring songs in", () => {
    const part = (id: string, name: string, mb: number, nonCommercial = false) => ({
      id, name, used_for: "", source: "", bytes: mb * 1e6, licence: nonCommercial ? "CC BY-NC-SA 4.0" : "MIT", non_commercial: nonCommercial, in_setup: false, installed: false,
    });
    const TOOLS = [part("yt-dlp", "yt-dlp", 36), part("quickjs", "QuickJS", 2)];
    const VIDEOS = Array.from({ length: 8 }, (_, n) => ({
      url: `https://www.youtube.com/watch?v=madeupid00${n}`, title: n % 3 ? "Copper Sky" : "Copper Sky (wersja akustyczna z koncertu w Nowym Dworze Mazowieckim, z całą orkiestrą)", channel: "Glass Orchard",
      duration: 200 + n, song: { artist: "Glass Orchard", title: "Copper Sky" }, thumbnail: "data:,",
    }));
    /** What the engine sends on the stream whose address has this in it. */
    const send = async (of: string, event: object) => {
      await page.js(`streams.filter(one => !one.isClosed && one.url.endsWith(${JSON.stringify(of)})).forEach(one => one.onmessage({ data: ${JSON.stringify(JSON.stringify(event))} })); 0`);
      await wait(30);
    };
    const search = async () => {
      await page.js(`{ const field = document.querySelector('[data-do="find"]'); field.value = "copper sky"; field.dispatchEvent(new Event("input", { bubbles: true })); field.focus(); } 0`);
      await page.key("Enter");
      await wait(100);
    };
    const closeAll = async () => {
      while (await count("dialog[open]")) {
        await page.key("Escape");
        await wait();
      }
    };
    before(async () => {
      await goTo("workshop");
      await page.js(`window.streams = []; window.realSource = window.EventSource; window.realFetch = window.fetch; window.youtubeNeeds = []; window.youtubeFails = null;
        window.EventSource = class { constructor(url) { this.url = url; streams.push(this); } close() { this.isClosed = true; } };
        window.fetch = (address, init) => {
          const answer = (body, status = 200) => Promise.resolve(new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } }));
          if (String(address).endsWith("/youtube/search")) return youtubeNeeds.length ? answer({ detail: "YouTube tools", downloads: youtubeNeeds }, 409) : youtubeFails ? answer({ detail: youtubeFails }, 502) : answer({ results: ${JSON.stringify(VIDEOS)} });
          if (String(address).endsWith("/youtube/inspect")) return answer({ artist: "Glass Orchard", title: "Copper Sky" });
          return realFetch(address, init);
        }; 0`);
    });
    after(async () => {
      await closeAll();
      await page.js(`window.EventSource = realSource; window.fetch = realFetch; window.lacks = {}; window.songNeeds = []; 0`);
    });

    test("add songs: empty, with results, and with a song that needs downloads", async () => {
      await page.js(`songNeeds = ${JSON.stringify([...TOOLS, part("aligner", "Tune Studio aligner", 1200, true)])}; 0`);
      const open = async () => {
        await closeAll();
        await press('[data-do="add"]');
      };
      await fits("add-empty", open, "dialog.add-songs");
      await fits("add-found", async () => (await open(), await search()), "dialog.add-songs");
      await fits("add-chosen", async () => {
        await open();
        await search();
        await press(".ukc-videos li:nth-child(2) > .button");
        await wait(300);
      }, "dialog.add-songs");
      assert.deepEqual(await page.js(`[...document.querySelectorAll("dialog .entry label")].map((one) => [one.querySelector("span").textContent, one.querySelector("input").value])`),
        [["WYKONAWCA", "Glass Orchard"], ["TYTUŁ", "Copper Sky"]], "a filled field still says what it is");
      assert.equal(await page.js(`document.querySelector(".ukc-videos li:nth-child(2) > .button").disabled`), true, "not twice");
      assert.equal(await count(".add-songs [data-download]"), 3);
      await page.js("songNeeds = []; 0");
      await closeAll();
    });

    test("the chart comes from USDB by default, which can be turned down", async () => {
      const source = '.add-songs [data-setting="lyrics.source"]';
      const advanced = () => page.js(`document.querySelector(".add-songs details").open = true; document.querySelector(".add-songs details").scrollIntoView(); 0`);
      await closeAll();
      await fits("add-usdb", async () => {
        await closeAll();
        await press('[data-do="add"]');
        await search();
        await press(".ukc-videos li:nth-child(2) > .button");
        await wait(300);
        await advanced();
      }, "dialog.add-songs");
      await closeAll();
      await speak("en");
      await press('[data-do="add"]');
      await advanced();
      await wait();
      assert.match(await text(`${source} .dropdown > button`), /^USDB chart, or LRCLIB \(default\)/);
      assert.match(await text(".add-songs details"), /needs your USDB login/);
      await press(`${source} .dropdown > button`);
      await page.js(`[...document.querySelectorAll('${source} [role=option]')].find((one) => one.textContent.trim() === "LRCLIB").click(); 0`);
      await wait();
      assert.doesNotMatch(await text(".add-songs details"), /needs your USDB login/);
      await closeAll();
    });

    test("the song's language: the app's own and English first, and typing jumps to a name", async () => {
      await closeAll();
      await speak("pl");
      await press('[data-do="add"]');
      await search();
      await press(".ukc-videos li:nth-child(2) > .button");
      await wait(300);
      const list = '.add-songs [data-setting="add.language"] .dropdown';
      await press(`${list} > button`);
      assert.deepEqual(await page.js(`[...document.querySelectorAll('${list} [role=option]')].slice(0, 3).map((one) => one.textContent.trim())`), ["Polski", "Angielski", "Afrikaans"]);
      await page.type("por");
      assert.equal(await page.js("document.activeElement.textContent.trim()"), "Portugalski");
      await page.key("Enter");
      assert.equal(await text(`${list} > button`), "Portugalski");
      await closeAll();
      await speak("en");
    });

    test("without a folder for songs it asks where to keep them, and again when a song needs it", async () => {
      const none = () => page.js(`window.realSources = window.realSources ?? answers.sources; answers.sources = []; answers.add_source = () => { answers.sources = realSources; tell("library-changed", null); return true; }; tell("library-changed", null); 0`);
      await closeAll();
      await none();
      await wait(150);
      assert.equal(await count("dialog.first-folder"), 1, "by itself");
      await fits("first-folder", async () => {
        await closeAll();
        await press('[data-do="own"]');
      }, "dialog.first-folder");
      await press('[data-do="folder-later"]');
      assert.deepEqual([await count("dialog.first-folder"), await count("dialog.ukc-start")], [0, 1]);
      await closeAll();
      await press('[data-do="add"]');
      assert.equal(await count('.add-songs [data-do="add-folder"]'), 1);
      await press('.add-songs [data-do="add-folder"]');
      await wait(150);
      assert.deepEqual([await count('.add-songs [data-do="add-folder"]'), await text(".add-songs .chosen .setting:last-of-type .dropdown")], [0, "Songs"]);
      await closeAll();
      await none();
      await wait(150);
      await press('[data-do="own"]');
      assert.deepEqual([await count("dialog.ukc-start"), await count("dialog.first-folder")], [0, 1], "the question first");
      await press('[data-do="choose-folder"]');
      await wait(150);
      assert.deepEqual([await count("dialog.ukc-start"), await count("dialog.first-folder")], [1, 0]);
      await closeAll();
    });

    test("a search that fails says why in the window", async () => {
      await page.js(`youtubeFails = "YouTube does not answer"; 0`);
      await press('[data-do="add"]');
      await search();
      assert.equal(await text('.add-songs [role="alert"]'), "YouTube does not answer");
      assert.equal(await count(".toast"), 0);
      await page.js("youtubeFails = null; 0");
      await search();
      assert.deepEqual([await count('.add-songs [role="alert"]'), await count(".ukc-videos li")], [0, VIDEOS.length]);
      await closeAll();
    });

    test("what a search needs is asked first; one that fails says so there, and only that one is fetched again", async () => {
      await page.js(`streams.length = 0; youtubeNeeds = ${JSON.stringify(TOOLS)}; 0`);
      await press('[data-do="add"]');
      await search();
      await fits("offer", async () => {}, "dialog.offer");
      assert.equal(await page.js("streams.length"), 0, "nothing comes without a yes");
      await press('[data-do="accept"]');
      await send("/yt-dlp", { phase: "download", percent: 40, done: 1, total: 2 });
      assert.deepEqual([await page.js(`document.querySelector('.offer [role="progressbar"]').ariaValueNow`), await count('.offer [data-state="waiting"]')], ["40", 1]);
      await send("/yt-dlp", { phase: "done", download: TOOLS[0] });
      await send("/quickjs", { phase: "error", message: "The connection was lost" });
      assert.equal(await text('.offer [data-download="quickjs"] [role="alert"]'), "The connection was lost");
      assert.deepEqual([await count(".toast"), await count('.offer [data-state="there"]')], [0, 1]);
      await press('[data-do="accept"]');
      assert.deepEqual(await page.js(`streams.map(one => one.url.split("/").at(-1))`), ["yt-dlp", "quickjs", "quickjs"]);
      await page.js("youtubeNeeds = []; 0");
      await send("/quickjs", { phase: "done", download: TOOLS[1] });
      await wait(100);
      assert.deepEqual([await count("dialog.offer"), await count(".ukc-videos li")], [0, VIDEOS.length], "then the search goes on by itself");
      await closeAll();
    });

    test("Cancel stops what is on its way", async () => {
      await page.js(`streams.length = 0; youtubeNeeds = ${JSON.stringify(TOOLS)}; 0`);
      await press('[data-do="add"]');
      await search();
      await press('[data-do="accept"]');
      await press(".offer .ukc-foot .button:first-child");
      assert.deepEqual([await count("dialog.offer"), await page.js("streams.map(one => !!one.isClosed)"), await count(".toast")], [0, [true], 0]);
      await page.js("youtubeNeeds = []; 0");
      await closeAll();
    });

    test("what the engine needs: how far each part and all of it is, and what did not come", async () => {
      const status = { state: "Ready", pid: 1, port: 1, version: "1", attached: false, byHand: false, canSwitchPriority: true, memoryMb: 4100, makesRoom: false, error: null };
      await page.js("lacks = { whisperx: false, aligner: false, notes: false }; 0");
      await tell("engine-changed", { ...status, state: "Starting" });
      await tell("engine-changed", status);
      await wait(150);
      if (!(await count(".setup"))) await press('[data-do="setup"]');
      await fits("setup", async () => {});
      assert.equal(await count('.setup [data-state="there"]'), 4);
      await press('[data-do="download"]');
      await send("/setup/download", { type: "done", step: "notes", message: "" });
      await send("/setup/download", { type: "progress", step: "whisperx", message: "", percent: 50 });
      await fits("setup-running", async () => {});
      // (362 + 750) of 3062 MB
      assert.equal(await text(".setup-sum b"), "36 %");
      await press('[data-do="later"]');
      assert.match(await text('[data-line="setup"] .ukc-detail'), /36 %/, "it goes on, and the list says how far it is");
      await press('[data-do="setup"]');
      await page.js("lacks = { aligner: false }; 0");
      await send("/setup/download", { type: "error", step: "aligner", message: "The connection was lost" });
      await send("/setup/download", { type: "complete" });
      await wait(150);
      await fits("setup-failed", async () => {});
      assert.equal(await text('.setup [data-state="failed"] [role="alert"]'), "The connection was lost");
      assert.match(await text('.setup [data-do="download"]'), /1\.2 GB/, "only what is missing is asked for again");
      await press('[data-do="later"]');
      await page.js("lacks = {}; 0");
    });
  });

  test("a song that is not found: the words are in the add dialog's search, which waits for Enter", async () => {
    await page.js(`window.sent = []; { const before = window.fetch; window.fetch = (address, init) => {
      if (String(address).endsWith("/youtube/search")) sent.push(JSON.parse(init.body).query);
      return before(address, init);
    }; } 0`);
    const wanted = "nothing: Żółć & gęśl";
    for (const language of ["en", "pl"]) {
      await speak(language);
      await goTo("songs");
      await page.js(`{ const field = document.querySelector(".ukp-search input"); field.value = ${JSON.stringify(`${wanted} `)}; field.dispatchEvent(new Event("input", { bubbles: true })); } 0`);
      await wait(200);
      await press('[data-do="make"]');
      await wait(300);
      assert.equal(await count("dialog.add-songs[open]"), 1);
      assert.deepEqual([await page.js(`document.querySelector('[data-do="find"]').value`), await focused()], [wanted, "find"], language);
      assert.deepEqual(await page.js("sent"), [], "nothing is sent by itself");
      assert.deepEqual(await page.js<string[]>("faults()"), []);
      await page.key("Enter");
      await wait(100);
      assert.deepEqual(await page.js("sent"), [wanted]);
      await page.js("sent.length = 0; 0");
      await page.key("Escape");
      await wait();
      assert.equal(await count("dialog[open]"), 0);
      // Opened in the Workshop, it is empty again
      await press('[data-do="add"]');
      assert.equal(await page.js(`document.querySelector('[data-do="find"]').value`), "");
      await page.key("Escape");
      await wait();
    }
    await goTo("songs");
    await press('[data-do="clear-search"]');
  });

  describe("Singing sessions", () => {
    const PEOPLE = ["Ania", "Tomek", "Babcia Zosia", "Kuba", "Ola"];
    const show = async (open: boolean) => {
      const counts = [31, 11, 19, 14, 23, 9];
      const all = counts.map((songs, i) => evening(i + 1, songs, open && i === 5 ? null : undefined)).reverse();
      fake.history = all.flatMap(({ id, startedAtUtc, songs }) => sing(startedAtUtc, songs, PEOPLE, id));
      const summaries = Object.fromEntries(await Promise.all(all.map(async ({ id }) => [id, await fake.summaryOf(id)] as const)));
      await page.js(`window.summaries = ${JSON.stringify(summaries)}; window.lines = ${JSON.stringify(await fake.scoreLines(null))};
        answers.session_summary = ({ sessionId }) => summaries[sessionId]; answers.score_lines = ({ sessionId }) => summaries[sessionId]?.scores ?? lines; 0`);
      await tell("sessions-changed", { open: open ? all[0] : null, past: open ? all.slice(1) : all, hasScores: true, singers: [] });
      await wait(150);
    };

    test("tonight, a past evening, all evenings and the questions fit", async () => {
      await party(["Kasia"]);
      await fits("sessions-tonight", async () => {
        await show(true);
        await goTo("sessions");
      });
      await fits("sessions-past", () => press('[data-evening="5"]'));
      await fits("sessions-all", () => press('[data-evening="all"]'));
    });

    test("ending the evening: nothing goes before the answer", async () => {
      await party(["Kasia"]);
      await show(true);
      await goTo("sessions");
      await press('[data-evening="6"]');
      await press('.ukp-page [data-do="end-evening"]');
      assert.equal(await focused(), "no");
      const ring = () => page.js(`getComputedStyle(document.activeElement).outlineStyle + " " + (parseFloat(getComputedStyle(document.activeElement).outlineWidth) > 1)`);
      assert.equal(await ring(), "solid true", "the safe answer shows its focus, though the mouse opened the question");
      if (pictures) writeFileSync(join(pictures, "en-question-end.png"), await page.picture());
      await page.key("Enter");
      assert.deepEqual([await count("dialog[open]"), await page.js("asked")], [0, []]);
      await press('.ukp-page [data-do="end-evening"]');
      await press('dialog [data-do="yes"]');
      assert.deepEqual(await page.js("asked"), ["end_the_evening"]);
    });

    test("removing a past evening", async () => {
      await show(true);
      await goTo("sessions");
      await press('[data-evening="5"]');
      await press('.ukp-page [data-do="remove-session"]');
      if (pictures) writeFileSync(join(pictures, "en-question-remove.png"), await page.picture());
      await press('dialog [data-do="yes"]');
      assert.deepEqual(await page.js("asked"), ["remove_session"]);
    });

    test("after a click on another place only that one is marked in the row", async () => {
      const marked = () => page.js(`[...document.querySelectorAll(".places [data-view]")].filter(el => getComputedStyle(el).backgroundColor !== "rgba(0, 0, 0, 0)").map(el => el.dataset.view)`);
      await goTo("sessions");
      await goTo("workshop");
      assert.deepEqual(await marked(), ["workshop"]);
      await goTo("sessions");
      assert.deepEqual(await marked(), ["sessions"]);
    });

    test("the evening that has ended is on the page until somebody goes elsewhere", async () => {
      await party(["Kasia"]);
      await tell("sessions-changed", { open: null, past: [evening(6, 9), evening(5, 23)], hasScores: true, singers: [] });
      await goTo("songs");
      await tell("evening-ended", 6);
      await wait();
      assert.equal(await count(".ukp-ended"), 1);
      assert.equal(await count('.places [data-view="sessions"][aria-current="page"]'), 1);
      await goTo("sing");
      await goTo("sessions");
      assert.equal(await count(".ukp-ended"), 0, "then it is one of the evenings");
    });
  });
});
