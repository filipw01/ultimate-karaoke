/** Between the songs: the cover, the status, the foot and what comes later, on the app's real page. */
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, describe, test } from "node:test";
import { type OpenPage, findChromium } from "../../../../packages/sofa/test/browser/chromium.ts";
import { faults } from "../../src/tv/check-boxes.ts";
import { openApp } from "./app-page.ts";

const chromium = findChromium();
/** TV_PICTURES=<folder>: every scene, in both languages. */
const pictures = process.env["TV_PICTURES"];


const NAMES = ["Kasia", "Maksymilian", "Ola i Tomek", "Wujek Zbyszek", "Aleksandra-Wiktoria", "Święćżółta", "Maksymilian Aleksander z Nowego Dworu", "Igor"];
const COLORS = ["blue", "red", "green", "yellow", "purple", "orange", "teal", "white"];
const TITLE_46 = "Zanim zgaśnie ostatnia lampa na Piotrkowskiej!";

interface Scene {
  title: string;
  artist?: string;
  singers: number;
  later?: number;
  cover?: string;
  duet?: boolean;
  heard?: number;
  phones?: number[];
  nobodyNamed?: boolean;
  /** Phones in the browser's warning. */
  help?: { name: string | null; browser: string; address: string }[];
}

const songOf = (id: string, title: string, artist: string, isDuet = false) => ({ id, title, artist, isDuet, voiceNames: isDuet ? ["Mara", "Joe"] : [null, null], unavailable: null });

/** Invented songs; `cover` names the picture the song has, if it has one. */
function party({ title, artist = "Mara Quill & Joe Tandy", singers, later = 4, cover, duet = false, heard = 0, phones = [], nobodyNamed = false, help = [] }: Scene) {
  const who = (i: number) => (nobodyNamed ? { voice: i + 1 } : { name: NAMES[i] });
  const lanes = Array.from({ length: singers }, (_, i) => ({
    who: who(i), voice: duet ? (i < 5 ? 0 : 1) : null, voiceName: duet ? (i < 5 ? "Mara" : "Joe") : null, mic: i + 1, from: null, keeps: i % 2 === 0, heard: i < heard,
  }));
  const mics = lanes.map(({ mic }) => ({ mic, label: `Microphone ${mic}`, usable: true, speaking: false, holder: null, phone: phones.includes(mic) }));
  const queue = [
    { id: 1, song: songOf(cover ?? "none", title, artist, duet), guest: null, who: { players: [] }, singers: [], named: lanes.map(({ who }) => ({ who, voice: null })) },
    ...Array.from({ length: later }, (_, i) => ({
      id: i + 2, song: songOf(`later${i}`, i % 2 ? "Paper Lanterns Over the Old Harbour" : "Copper Sky", i % 2 ? "The Slow Tides" : "Vera Lind"),
      guest: null, who: { players: [] }, singers: [], named: [{ who: { name: NAMES[i % 4] }, voice: null }],
    })),
  ];
  return {
    players: COLORS.map((color, i) => ({ id: i + 1, color, active: true, mark: i % 3 === 2 ? "striped" : "plain", difficulty: "Medium" })),
    newSongsFor: [], queue, requests: [], evening: NAMES.slice(0, 4), leftOver: true, floor: { mics, lanes, mayStart: false }, phoneHelp: help,
    stage: { state: "Idle", song: null, loading: null, guest: null, who: { players: [] }, singers: [], canLoad: false },
  };
}

/** `name`, its size: drawn in the page, so no picture of anybody's is kept. */
const COVERS = { big: [800, 800], small: [150, 150], wide: [480, 320] } as const;

const SCENES: Record<string, Scene> = {
  "two singers": { title: "Two Umbrellas", singers: 2, cover: "big", heard: 1 },
  "one singer": { title: "Waterloo", artist: "ABBA", singers: 1, later: 0, cover: "big" },
  "four singers, a long title": { title: TITLE_46, singers: 4, cover: "small" },
  "eight singers, a duet, four phones": { title: "Two Umbrellas", singers: 8, duet: true, cover: "wide", phones: [2, 4, 6, 8], heard: 3, later: 9 },
  "nobody named": { title: "Copper Sky", singers: 2, nobodyNamed: true },
  "five singers, a long title": { title: TITLE_46, singers: 5, cover: "big", later: 9 },
  "six singers, a long title": { title: TITLE_46, singers: 6, cover: "small" },
  "seven singers, a long title": { title: TITLE_46, singers: 7, later: 9 },
  "eight singers, a duet, a long title": { title: TITLE_46, singers: 8, duet: true, cover: "wide", later: 9 },
  "eight singers, a long title": { title: TITLE_46, singers: 8, cover: "big", later: 9, heard: 8 },
  "a phone as microphone": { title: "Paper Lanterns", artist: "The Slow Tides", singers: 3, cover: "big", phones: [2] },
  "no cover, all heard": { title: TITLE_46, artist: "Bright Water", singers: 2, heard: 2, later: 2 },
};

/** What of the text is not 4.5 to 1 over a white video, as colours and shades are in the styles. */
const CONTRAST = `(() => {
  const rgba = text => { const [r, g, b, a = 1] = text.match(/[\\d.]+/g).map(Number); return [r, g, b, a]; };
  const over = ([r, g, b, a], under) => [r, g, b].map((part, i) => part * a + under[i] * (1 - a));
  const light = color => { const [r, g, b] = color.map(one => { const c = one / 255; return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  // The shade of tv.css: from the left 0.95, at 45 % 0.8, at the right 0.7
  const shade = x => { const at = x / innerWidth; return at < 0.45 ? 0.95 - (at / 0.45) * 0.15 : 0.8 - ((at - 0.45) / 0.55) * 0.1; };
  const wrong = [];
  for (const node of document.querySelectorAll(".tv-next *, .tv-then *, .tv-add *, .tv-next, .foot *")) {
    if (![...node.childNodes].some(child => child.nodeType === 3 && child.textContent.trim())) continue;
    const box = node.getBoundingClientRect();
    if (!box.width || getComputedStyle(node).visibility === "hidden") continue;
    const path = [];
    for (let up = node; up && !up.matches(".shell"); up = up.parentElement) path.unshift(up);
    let under = over([13, 11, 26, shade(box.right)], [255, 255, 255]), seen = 1;
    for (const up of path) {
      const style = getComputedStyle(up);
      seen *= Number(style.opacity);
      under = over(rgba(style.backgroundColor), under);
    }
    if (!seen) continue;
    const [r, g, b, a] = rgba(getComputedStyle(node).color);
    const text = over([r, g, b, a * seen], under);
    const ratio = (Math.max(light(text), light(under)) + 0.05) / (Math.min(light(text), light(under)) + 0.05);
    // The white pill of the row and buttons have their own ground
    if (ratio < 4.5) wrong.push(node.textContent.trim().slice(0, 30) + ": " + ratio.toFixed(2));
  }
  return wrong;
})()`;

describe("between the songs", { skip: chromium ? false : "there is no Chromium: give its path in CHROMIUM" }, () => {
  let page: OpenPage;
  let folder: string;
  let revision = 0;
  const tell = (event: string, payload: object) => page.js(`tell(${JSON.stringify(event)}, ${JSON.stringify(payload)}); 0`);
  const wait = (ms: number) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const show = async (scene: Scene) => {
    await tell("party-changed", { ...party(scene), revision: ++revision });
    await wait(150);
  };
  const speak = async (language: string) => {
    await page.js(`answers.app_texts = () => texts(${JSON.stringify(language)}); tell("room-changed", "language"); 0`);
    await wait(30);
  };
  const box = (selector: string) =>
    page.js<{ x: number; y: number; width: number; height: number }>(`(({ x, y, width, height }) => ({ x, y, width, height }))(document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect())`);
  const style = (selector: string, property: string) => page.js<string>(`getComputedStyle(document.querySelector(${JSON.stringify(selector)})).getPropertyValue(${JSON.stringify(property)})`);
  /** A mouse that moves: two places, so it is not one that lies still. */
  const move = () =>
    page.js(`for (const screenX of [10, 40]) dispatchEvent(new PointerEvent("pointermove", { screenX, screenY: 10, bubbles: true })); new Promise(done => setTimeout(done, 30))`);

  before(async () => {
    folder = mkdtempSync(join(tmpdir(), "covers-"));
    mkdirSync(join(folder, "cover"));
    page = await openApp(chromium!, folder);
    for (const [name, [width, height]] of Object.entries(COVERS)) {
      const data = await page.js<string>(`(() => {
        const canvas = Object.assign(document.createElement("canvas"), { width: ${width}, height: ${height} }), at = canvas.getContext("2d");
        const sky = at.createLinearGradient(0, 0, ${width}, ${height});
        sky.addColorStop(0, "#e8793a"); sky.addColorStop(1, "#5a2a83");
        at.fillStyle = sky; at.fillRect(0, 0, ${width}, ${height});
        at.fillStyle = "#ffe9c7"; at.beginPath(); at.arc(${width} * 0.7, ${height} * 0.35, ${Math.min(width, height)} * 0.18, 0, 7); at.fill();
        at.strokeStyle = "#111"; at.lineWidth = ${width} / 60; at.strokeRect(${width} / 40, ${width} / 40, ${width} - ${width} / 20, ${height} - ${width} / 20);
        return canvas.toDataURL("image/png").split(",")[1];
      })()`);
      writeFileSync(join(folder, "cover", name), Buffer.from(data, "base64"));
    }
    const qr = Array.from({ length: 33 }, (_, y) => Array.from({ length: 33 }, (_, x) => (x * y + x) % 3 === 0));
    await tell("songbook-changed", { status: { isRunning: true }, urls: [], qr, url: "http://198.51.100.146:47470" });
    await tell("music-changed", { isEnabled: true, song: songOf("m", "A Very Long Name of a Song Between the Songs, Remastered", "Vera Lind") });
    await page.js(`window.faults = ${faults}; 0`);
    await page.size(1920, 1080);
    if (pictures) mkdirSync(pictures, { recursive: true });
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    if (folder) rmSync(folder, { recursive: true, force: true });
    assert.deepEqual(complaints, [], "no errors, no warnings of Solid");
  });

  for (const [name, scene] of Object.entries(SCENES)) {
    test(name, async () => {
      for (const language of ["en", "pl"]) {
        await speak(language);
        await show(scene);
        if (pictures) {
          await page.js(`if (!document.getElementById("video")) document.body.insertAdjacentHTML("afterbegin", '<div id="video" style="position:fixed;inset:0;z-index:-1;background:linear-gradient(120deg,#9fd3ff,#fff 55%,#ffd36b)"></div>'); 0`);
          writeFileSync(join(pictures, `${language}-next-${name.replaceAll(/[^a-z0-9]+/g, "-")}.png`), await page.picture());
          await page.js(`document.getElementById("video").remove(); 0`);
        }
        assert.deepEqual(await page.js<string[]>("faults()"), [], language);
        const small = await page.js<string[]>(`[...document.querySelectorAll(".shell *")].filter(node =>
          [...node.childNodes].some(child => child.nodeType === 3 && child.textContent.trim()) && node.getClientRects().length && getComputedStyle(node).visibility !== "hidden" && parseFloat(getComputedStyle(node).fontSize) < 24
        ).map(node => node.textContent.trim().slice(0, 30) + " " + getComputedStyle(node).fontSize)`);
        assert.deepEqual(small, [], language);
        assert.deepEqual(await page.js<string[]>(CONTRAST), [], language);
        const lines = await page.js<number>(`(() => { const title = document.querySelector(".tv-title"); return Math.round(title.offsetHeight / parseFloat(getComputedStyle(title).lineHeight)); })()`);
        assert.ok(lines <= 2, `${language}: the title takes ${lines} lines`);
      }
    });
  }

  /** Where the next song's things are: none of them may move when the card comes. */
  const placed = () =>
    page.js<number[][]>(`[...document.querySelectorAll(".tv-cover, .tv-next > :not(.tv-status), .tv-singer, .tv-seat, .tv-add")].map(one => { const { x, y, width, height } = one.getBoundingClientRect(); return [x, y, width, height].map(Math.round); })`);
  /** The card and what of the next song or the code it lies over. */
  const under = () =>
    page.js<string[]>(`(() => {
      const card = document.querySelector(".tv-warning").getBoundingClientRect();
      const found = [...document.querySelectorAll(".tv-next > *, .tv-singer, .tv-seat, .tv-add, .foot > *")].filter(one => {
        const box = one.getBoundingClientRect();
        return box.width && box.height && box.left < card.right - 1 && box.right > card.left + 1 && box.top < card.bottom - 1 && box.bottom > card.top + 1;
      });
      return found.map(one => one.className || one.tagName);
    })()`);
  const stuck = (browser: string, name: string | null = "Maksymilian Aleksander z Nowego Dworu") => ({ name, browser, address: "192.168.100.120" });

  for (const singers of [1, 2, 3, 4, 5, 6, 7, 8]) {
    test(`somebody is stuck in the warning while ${singers} wait: the next song stays where it is`, async () => {
      for (const language of ["en", "pl"]) {
        await speak(language);
        for (const browser of ["iphone", "android"]) {
          const scene: Scene = { title: TITLE_46, singers, cover: "big", later: 9, duet: singers === 8 };
          await show(scene);
          const before = await placed();
          await show({ ...scene, help: [stuck(browser)] });
          if (pictures) writeFileSync(join(pictures, `${language}-warning-${browser}-${singers}-singers.png`), await page.picture());
          const at = `${language}, ${browser}`;
          assert.deepEqual(await placed(), before, at);
          assert.deepEqual(await under(), [], at);
          assert.deepEqual(await page.js<string[]>("faults()"), [], at);
          assert.deepEqual(await page.js<string[]>(CONTRAST), [], at);
          assert.equal(await style(".tv-then", "visibility"), "hidden", at);
          const card = await page.js<{ text: string; smallest: number; steps: number }>(`(() => { const card = document.querySelector(".tv-warning");
            return { text: card.textContent, steps: card.querySelectorAll("li").length, smallest: Math.min(...[...card.querySelectorAll("*")].filter(one => one.childElementCount === 0 && one.textContent.trim()).map(one => parseFloat(getComputedStyle(one).fontSize))) }; })()`);
          assert.ok(card.text.includes("192.168.100.120"), card.text);
          assert.equal(card.steps, browser === "iphone" ? 3 : 2, at);
          assert.ok(card.smallest >= 24, `${at}: ${card.smallest}px`);
        }
      }
    });
  }

  test("the card: the newest of the stuck, nobody's name, gone when they are through", async () => {
    await speak("en");
    await show({ title: "D", singers: 2, help: [stuck("android", "Ola"), stuck("iphone", null)] });
    assert.equal(await page.js(`document.querySelector(".tv-warning strong").textContent`), "An iPhone shows a warning?");
    await show({ title: "D", singers: 2, help: [stuck("android", "Ola")] });
    assert.equal(await page.js(`document.querySelector(".tv-warning strong").textContent`), "Ola's phone shows a warning?");
    assert.ok(await page.js(`document.querySelector(".tv-warning ol").textContent.includes("Proceed to 192.168.100.120")`));
    await show({ title: "D", singers: 2 });
    assert.equal(await page.js(`!!document.querySelector(".tv-warning")`), false);
    assert.equal(await style(".tv-then", "visibility"), "visible");
  });

  test("at the start of the evening: phones among the microphones, and the card for one that is stuck", async () => {
    const mics = [
      { mic: 1, label: "Blue", usable: true, speaking: false, holder: { name: "Kasia" }, phone: false },
      { mic: 2, label: "Red", usable: true, speaking: false, holder: { name: "Maksymilian" }, phone: false },
      { mic: 3, label: "Ola i Tomek's phone", usable: true, speaking: true, holder: { name: "Ola i Tomek" }, phone: true },
      { mic: 4, label: "Wujek Zbyszek's phone", usable: true, speaking: false, holder: { name: "Wujek Zbyszek" }, phone: true },
    ];
    for (const language of ["en", "pl"]) {
      await speak(language);
      const now = party({ title: "D", singers: 0 });
      await tell("party-changed", { ...now, queue: [], floor: { mics, lanes: [], mayStart: false }, phoneHelp: [stuck("iphone", "Kuba")], revision: ++revision });
      await wait(150);
      assert.deepEqual(await page.js<string[]>("faults()"), [], language);
      assert.equal(await page.js(`document.querySelectorAll(".tv-mic .tv-phone svg").length`), 2, language);
      assert.equal(await page.js(`document.querySelectorAll(".tv-warning li").length`), 3, language);
      if (pictures) writeFileSync(join(pictures, `${language}-start-with-phones.png`), await page.picture());
    }
  });

  test("Settings, Microphones: a phone has no device to choose", async () => {
    await speak("en");
    await show({ title: "D", singers: 0 });
    const player = (id: number, phone: boolean) => ({
      id, phone, name: phone ? "Ola's phone" : `Microphone ${id}`, color: COLORS[id - 1], active: true, difficulty: "Medium",
      mic: { deviceId: phone ? "phone:abc" : "usb receiver", side: phone ? "Mono" : "Left" }, micNote: null, micBlocked: false, micOptions: [], inputGainDb: 0, gateDb: -40, mixGain: 1, mixMuted: false, micDelayMs: 120, calibrated: true, open: false,
    });
    const view = { revision: 5, input: { players: [player(1, false), player(2, true)], status: "", calibration: null, inSong: false, canAddPlayer: true }, output: { options: [], game: { key: "k", name: "TV", gain: 1, playingKey: "k", note: null }, gameName: "TV", latencyMs: 0, syncTestRuns: false, syncTestBlocked: null } };
    const room = {
      players: [1, 2].map((id) => ({ id, connected: true, name: id === 2 ? "Ola's phone" : "Microphone 1", color: COLORS[id - 1], mark: "plain" })), heard: null,
      defaults: { difficulty: "Medium", manualStart: false, askNewMic: true, holdPicture: true, voices: 1, music: 1, vocals: 1, between: 1 }, between: true, notes: true, points: true, speed: false, hiding: 0,
    };
    await page.js(`answers.room_settings = ${JSON.stringify(JSON.stringify(room))}; answers.audio_view = ${JSON.stringify(view)}; 0`);
    await tell("audio-changed", view);
    await page.js(`document.querySelector('.places [data-view="settings"]').click(); 0`);
    await wait(300);
    const rows = await page.js<string[]>(`[...document.querySelectorAll(".uks-mics .uks-row:not(.head)")].map(row => row.textContent)`);
    assert.equal(rows.length, 2, rows.join(" | "));
    assert.ok(rows[1]!.includes("A phone") && !rows[1]!.includes("phone:abc"), rows[1]);
    await page.js(`document.querySelectorAll(".uks-mics .uks-row:not(.head)")[1].querySelector("button")?.click(); 0`);
    await wait(150);
    if (pictures) writeFileSync(join(pictures, "en-settings-microphones-with-a-phone.png"), await page.picture());
    await page.js(`document.querySelector('.places [data-view="sing"]').click(); 0`);
  });

  test("the badge and the name stand on one middle line", async () => {
    await speak("en");
    await show(SCENES["four singers, a long title"]!);
    const off = await page.js<number[]>(`[...document.querySelectorAll(".tv-singer strong")].map(line => {
      const [badge, name] = [line.querySelector(".uks-badge"), line.querySelector("span:not(.uks-badge)")].map(one => one.getBoundingClientRect());
      return Math.abs(badge.y + badge.height / 2 - (name.y + name.height / 2));
    })`);
    assert.equal(off.length, 4);
    assert.ok(off.every((by) => by <= 1), off.join());
  });

  test("waiting is a sentence, not a button", async () => {
    await speak("en");
    await show({ title: "Two Umbrellas", singers: 2, heard: 1 });
    assert.equal(await page.js(`document.querySelector(".tv-status").textContent`), "Waiting for Maksymilian");
    assert.equal(await style(".tv-status", "background-color"), "rgba(0, 0, 0, 0)");
    assert.equal(await style(".tv-status", "border-top-width"), "0px");
    assert.equal(await style(".tv-status", "color"), "rgb(255, 217, 160)");
    assert.ok(await page.js(`!!document.querySelector(".tv-hint").textContent.includes("starts by itself")`));
    // No microphone, nothing to wait for: what starts it stands where everything else does
    await show({ title: "Two Umbrellas", singers: 0 });
    assert.equal(await page.js(`!!document.querySelector(".tv-status")`), false);
    assert.equal((await box(".tv-hint")).x, (await box(".tv-title")).x);
  });

  test("a big cover fills the square, a small one is at most twice its size, a wide one is whole", async () => {
    await show({ title: "A", singers: 2, cover: "big" });
    const square = await box(".tv-cover");
    assert.ok(Math.abs(square.width - 580) <= 2 && square.width === square.height, `${square.width}`);
    assert.equal((await box(".tv-cover img")).width, square.width);
    await show({ title: "B", singers: 2, cover: "small" });
    assert.equal((await box(".tv-cover img")).width, 300);
    assert.ok(await page.js(`!!document.querySelector(".tv-cover-wash")`), "its colours behind it");
    await show({ title: "C", singers: 2, cover: "wide" });
    const wide = await box(".tv-cover img");
    assert.ok(Math.abs(wide.width / wide.height - 1.5) < 0.01 && wide.width <= square.width, `${wide.width} × ${wide.height}`);
  });

  test("a song without a cover has its pattern, and a cover moves nothing", async () => {
    await show({ title: "D", artist: "Bright Water", singers: 2 });
    assert.equal(await page.js(`document.querySelector(".tv-cover").dataset.initials`), "BW");
    assert.equal(await style(".tv-cover img", "visibility"), "hidden");
    assert.equal(await page.js(`!!document.querySelector(".tv-cover-wash")`), false);
    const without = [await box(".tv-cover"), await box(".tv-next")];
    await show({ title: "D", artist: "Bright Water", singers: 2, cover: "big" });
    assert.deepEqual([await box(".tv-cover"), await box(".tv-next")], without);
  });

  test("a song that is only being loaded has the same screen, and the cover stays where it is", async () => {
    await speak("en");
    const now = party({ title: "D", artist: "Bright Water", singers: 2, later: 0 });
    await tell("party-changed", { ...now, queue: [], floor: { mics: [], lanes: [], mayStart: false }, stage: { ...now.stage, loading: { title: "D", artist: "Bright Water" } }, revision: ++revision });
    await wait(150);
    assert.deepEqual(await page.js(`[document.querySelector(".tv-status").textContent, document.querySelector(".tv-cover").dataset.initials]`), ["Loading…", "BW"]);
    const loading = await box(".tv-cover");
    await show({ title: "D", artist: "Bright Water", singers: 2, later: 0 });
    assert.deepEqual(await box(".tv-cover"), loading);
  });

  test("two later songs and how many more", async () => {
    await speak("en");
    for (const [later, rows, more] of [[9, 2, "+7 more"], [3, 2, "+1 more"], [2, 2, null], [0, 0, null]] as const) {
      await show({ title: "E", singers: 2, later });
      assert.deepEqual(await page.js(`[document.querySelectorAll(".tv-then li").length, document.querySelector(".tv-more")?.textContent ?? null]`), [rows, more], `${later}`);
    }
  });

  test("the sessions and the gear are only in the row; the end of the evening comes with the remote, the mouse or Tab", async () => {
    await speak("en");
    await show({ title: "Two Umbrellas", singers: 2, cover: "big" });
    const end = '.foot [data-do="end-evening"]';
    for (const selector of ['.foot [data-do="sessions"]', '.foot [data-do="settings"]']) assert.equal(await style(selector, "visibility"), "hidden", selector);
    assert.equal(await style(end, "opacity"), "0");
    const music = await box(".foot-music");
    await move();
    assert.equal(await style(end, "opacity"), "1");
    assert.deepEqual(await box(".foot-music"), music, "the music does not move");
    const [button, code] = [await box(end), await box(".tv-add")];
    assert.ok(button.x + button.width < code.x, "clear of the code");
    if (pictures) writeFileSync(join(pictures, "en-next-remote-moved.png"), await page.picture());
    // Hidden again, the keyboard still finds it
    await wait(10_500);
    assert.equal(await style(end, "opacity"), "0");
    for (let i = 0; i < 20 && (await page.js(`document.activeElement?.dataset.do`)) !== "end-evening"; i++) await page.key("Tab");
    assert.equal(await page.js(`document.activeElement?.dataset.do`), "end-evening");
    assert.equal(await style(end, "opacity"), "1");
  });
});
