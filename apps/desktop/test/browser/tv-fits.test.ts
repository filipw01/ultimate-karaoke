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
const party = (change: object) => ({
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

const SCENES: Record<string, { party: object; phones: boolean }> = {
  "start, 1 microphone": { party: start(1), phones: true },
  "start, 2 microphones": { party: start(2), phones: true },
  "start, 4 microphones": { party: start(4), phones: true },
  "start, 4 microphones, their singers": { party: start(4, NAMES), phones: true },
  "start, 4 microphones, 14 singers": { party: start(4, [...NAMES, ...Array.from({ length: 10 }, (_, i) => `Guest number ${i + 1}`)]), phones: true },
  "start, 4 microphones, phones off": { party: start(4), phones: false },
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
        await tell("songbook-changed", { status: { isRunning: scene.phones }, urls: [], qr: scene.phones ? qr : null, url: scene.phones ? "http://192.168.188.146:4747" : null });
        await tell("party-changed", { ...scene.party, revision: ++revision });
        for (const isEnabled of [false, true]) {
          await tell("music-changed", { isEnabled, song: isEnabled ? song(LONG, "Queen feat. Everybody Else on the Stage") : null });
          for (const [width, height] of SIZES) {
            await page.size(width, height);
            for (const fault of await page.js<string[]>("faults()")) wrong.push(`${width} × ${height}, ${language}, music ${isEnabled ? "on" : "off"}: ${fault}`);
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
});
