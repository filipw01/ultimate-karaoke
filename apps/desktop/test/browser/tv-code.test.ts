/** The code to scan on the TV's page: a click shows it large, and what is drawn says the address. */
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, test } from "node:test";
import { type OpenPage, findChromium } from "../../../../packages/sofa/test/browser/chromium.ts";
import { faults } from "../../src/tv/check-boxes.ts";
import { openApp } from "./app-page.ts";

const chromium = findChromium();
/** TV_PICTURES=<folder>: the start, between the songs and the large code, in both languages. */
const pictures = process.env["TV_PICTURES"];
const decoder = join(import.meta.dirname, "decode-qr.py");
const canDecode = spawnSync("python3", ["-I", decoder]).status === 0;

const URL = "http://198.51.100.146:47470";
/** A TV in a camera: a little blurred, and darker than it is. */
const CAMERA = "blur(0.7px) brightness(0.6)";
/** The code of `URL` as the core makes it, with its white edge. */
const SQUARES = [
  ".................................", ".................................", ".................................", ".................................",
  "....#######...#.##....#######....", "....#.....#.#.#..###..#.....#....", "....#.###.#.....#..#..#.###.#....", "....#.###.#.###.##.##.#.###.#....",
  "....#.###.#..#....#...#.###.#....", "....#.....#.##.##..#..#.....#....", "....#######.#.#.#.#.#.#######....", ".............###..##.............",
  "....#####.####.###.###.#.#.#.....", "....#....#....#.#.#..#.....#.....", "....##.#..#.#.#.#.###..#.#.##....", "......##.#..#...#..#..#.#...#....",
  "..........#.###..#.##.###.###....", "....####.#.###.##.#......#.#.....", "....#..#..#...#..###.#.#.#.##....", "....#.#.#..#..##....#....#..#....",
  "....#.###.###.#..#..#####.#......", "............##.######...###......", "....#######.#...##..#.#.#####....", "....#.....#........##...##.#.....",
  "....#.###.#.###..#.########......", "....#.###.#.##.##.#...###.###....", "....#.###.#.#.....##.#....#.#....", "....#.....#.#..#....######..#....",
  "....#######.###..#.#.########....",
  ".................................", ".................................", ".................................", ".................................",
].map((row) => [...row].map((square) => square === "#"));

const song = (title: string) => ({ id: title, title, artist: "Vera Lind", isDuet: false, voiceNames: [null, null], unavailable: null });
const party = (queue: object[]) => ({
  players: ["blue", "red"].map((color, i) => ({ id: i + 1, color, active: true, mark: "plain", difficulty: "Medium" })),
  newSongsFor: [], queue, requests: [], evening: ["Kasia", "Igor"], leftOver: true,
  floor: { mics: [1, 2].map((mic) => ({ mic, label: `Microphone ${mic}`, usable: true, speaking: false, holder: null })), lanes: [], mayStart: false },
  stage: { state: "Idle", song: null, loading: null, guest: null, who: { players: [] }, singers: [], canLoad: false },
});
const next = { id: 1, song: song("Copper Sky"), guest: null, who: { players: [] }, singers: [], named: [{ who: { name: "Kasia" }, voice: null }] };
/** Where a code stands: the page, and its canvas. */
const PLACES = [
  { name: "start", party: party([]), code: ".tv-start .tv-code" },
  { name: "between", party: party([next]), code: ".tv-add .tv-code-small" },
];

describe("the code to scan", { skip: chromium ? false : "there is no Chromium: give its path in CHROMIUM" }, () => {
  let page: OpenPage;
  let revision = 0;
  const tell = (event: string, payload: object) => page.js(`tell(${JSON.stringify(event)}, ${JSON.stringify(payload)}); 0`);
  const wait = (ms = 80) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const isLarge = () => page.js<boolean>(`!!document.querySelector(".ukd-full-code")`);
  const speak = async (language: string) => {
    await page.js(`answers.app_texts = () => texts(${JSON.stringify(language)}); tell("room-changed", "language"); 0`);
    await wait();
  };
  const show = async (scene: (typeof PLACES)[number]) => {
    await tell("party-changed", { ...scene.party, revision: ++revision });
    await wait(200);
  };
  /** As the core does when the page asks for the code, or when it takes it away itself. */
  const core = (on: boolean) => page.js(`answers.show_songbook_code({ on: ${on} }); new Promise(done => setTimeout(done, 80))`);

  /** What the codes inside this element say, as they are on the screen, or as a camera sees them there, with `filter`. */
  async function read(selector: string, filter = "none"): Promise<string[]> {
    const picture = (await page.picture()).toString("base64");
    const found = await page.js<{ width: number; height: number; grey: string }>(`new Promise(done => {
      const box = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(), image = new Image();
      image.onload = () => {
        const [x, y, width, height] = [box.x - 8, box.y - 8, box.width + 16, box.height + 16].map(Math.round);
        const at = Object.assign(document.createElement("canvas"), { width, height }).getContext("2d");
        at.filter = ${JSON.stringify(filter)};
        at.drawImage(image, -x, -y);
        const rgba = at.getImageData(0, 0, width, height).data;
        let grey = "";
        for (let i = 0; i < rgba.length; i += 4) grey += String.fromCharCode(Math.round(0.299 * rgba[i] + 0.587 * rgba[i + 1] + 0.114 * rgba[i + 2]));
        done({ width, height, grey: btoa(grey) });
      };
      image.src = "data:image/png;base64,${picture}";
    })`);
    const { stdout, status, stderr } = spawnSync("python3", ["-I", decoder, String(found.width), String(found.height)], { input: Buffer.from(found.grey, "base64"), encoding: "utf8" });
    assert.equal(status, 0, stderr);
    return stdout.split("\n").filter(Boolean);
  }

  before(async () => {
    page = await openApp(chromium!);
    await page.js(`window.faults = ${faults}; let layer = 0;
      answers.show_songbook_code = ({ on }) => { setTimeout(() => tell("game-layer-changed", { revision: ++layer, isUp: false, isCodeFullScreen: on }), 20); return null; }; 0`);
    await page.size(1920, 1080);
    await tell("songbook-changed", { status: { isRunning: true, pinEnabled: true, pin: "4821" }, urls: [], qr: SQUARES, url: URL });
    if (pictures) mkdirSync(pictures, { recursive: true });
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], "no errors, no warnings of Solid");
  });

  for (const place of PLACES) {
    test(`${place.name}: a click or Enter shows it large, a click or Escape closes it, and the focus is on the code again`, async () => {
      await page.size(1920, 1080);
      await show(place);
      const isFocused = () => page.js<boolean>(`document.activeElement === document.querySelector(${JSON.stringify(place.code)}).closest("button")`);
      assert.equal(await page.js<string>(`getComputedStyle(document.querySelector(${JSON.stringify(place.code)})).cursor`), "pointer");

      await page.click(place.code);
      await wait();
      assert.ok(await isLarge(), "a click opens it");
      const lines = await page.js<string>(`document.querySelector(".ukd-full-code").innerText`);
      assert.ok(lines.includes(URL) && lines.includes("4821") && lines.includes("camera") && !/key|press/i.test(lines), lines);
      await page.click(".ukd-full-code");
      await wait();
      assert.ok(!(await isLarge()), "a click closes it");
      assert.ok(await isFocused(), "the focus is back after a click");

      await page.key("Enter");
      await wait();
      assert.ok(await isLarge(), "Enter opens it");
      await page.key("Escape");
      await wait();
      assert.ok(!(await isLarge()), "Escape closes it");
      assert.ok(await isFocused(), "the focus is back after Escape");

      await page.click(place.code);
      await wait();
      await core(false);
      assert.ok(!(await isLarge()), "it goes when the core takes it away, as when a song starts");
    });

    test(`${place.name}: what is drawn says the address, small and large`, { skip: canDecode ? false : "there is no libquirc to read the code with" }, async () => {
      for (const [width, height] of [[1920, 1080], [1280, 720]] as const) {
        await page.size(width, height);
        await show(place);
        assert.deepEqual(await read(place.code), [URL], `small, ${width} × ${height}`);
        assert.deepEqual(await read(place.code, CAMERA), [URL], `small through a camera, ${width} × ${height}`);
        await core(true);
        await wait(200);
        assert.deepEqual(await page.js<string[]>(`(() => { const card = document.querySelector(".ukd-full-code-card").getBoundingClientRect(); return card.top < 0 || card.bottom > innerHeight || [...document.querySelectorAll(".ukd-full-code p")].some(line => { const box = line.getBoundingClientRect(); return box.top < 0 || box.bottom > innerHeight; }) ? ["leaves the screen"] : []; })()`), []);
        assert.deepEqual(await read(".ukd-full-code-card"), [URL], `large, ${width} × ${height}`);
        assert.deepEqual(await read(".ukd-full-code-card", CAMERA), [URL], `large through a camera, ${width} × ${height}`);
        await core(false);
      }
    });
  }

  test("a song queued while it is large draws the screen anew: the focus goes to the code that is there now", async () => {
    const [start, between] = PLACES;
    await page.size(1920, 1080);
    await show(start!);
    await page.click(start!.code);
    await wait();
    await show(between!);
    assert.ok(await isLarge(), "it stays");
    await page.key("Escape");
    await wait();
    assert.ok(await page.js<boolean>(`document.activeElement === document.querySelector(${JSON.stringify(between!.code)}).closest("button")`));
    await show(start!);
  });

  test("pictures", { skip: pictures ? false : "TV_PICTURES is not set" }, async () => {
    await page.size(1920, 1080);
    for (const language of ["en", "pl"]) {
      await speak(language);
      for (const place of PLACES) {
        await show(place);
        await page.js("document.activeElement.blur(); 0");
        writeFileSync(join(pictures!, `${language}-${place.name}.png`), await page.picture());
      }
      await core(true);
      await wait(200);
      writeFileSync(join(pictures!, `${language}-large.png`), await page.picture());
      await core(false);
    }
  });
});
