/** What the TV offers between songs without a mouse: Tab and Enter reach it, and no letter does. The music also on the Songs page. */
import assert from "node:assert/strict";
import { after, before, beforeEach, describe, test } from "node:test";
import { type OpenPage, findChromium } from "../../../../packages/sofa/test/browser/chromium.ts";
import { openApp } from "./app-page.ts";

const chromium = findChromium();

describe("the TV's controls between songs, with real keys", { skip: chromium ? false : "there is no Chromium: give its path in CHROMIUM" }, () => {
  let page: OpenPage;
  before(async () => {
    page = await openApp(chromium!);
    await page.size(1920, 1080);
    await page.js(`window.asked = [];
      for (const command of ["switch_music", "skip_music", "load_song", "load_next", "transport", "remove_singer", "end_the_evening", "remove_session"]) answers[command] = args => (asked.push(command), null);
      tell("music-changed", { isEnabled: true, song: { id: "1", title: "Waterloo", artist: "ABBA" } }); 0`);
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], "no errors, no warnings of Solid");
  });
  beforeEach(() => page.js("asked.length = 0; document.activeElement?.blur(); 0"));

  const focused = () => page.js<string>(`(() => { const on = document.activeElement; return on.closest(".view-row") ? "row" : on.dataset.do ?? on.getAttribute("role") ?? on.tagName; })()`);
  /** Tab until the focus is there. */
  async function tabTo(goal: string) {
    const way: string[] = [];
    while (way.at(-1) !== goal && way.length < 12) {
      await page.key("Tab");
      way.push(await focused());
    }
    assert.equal(way.at(-1), goal, way.join(" → "));
  }
  async function reaches() {
    assert.equal(await page.js(`[...document.querySelectorAll(".tv kbd, .tv-music kbd")].length`), 0, "no key beside a control");
    for (const key of ["m", "n"]) await page.key(key);
    assert.deepEqual(await page.js("asked"), [], "M and N do nothing");
    await tabTo("switch");
    assert.equal(await page.js(`!!document.querySelector(".view-row")`), false, "the row has closed");
    await page.key("Enter");
    assert.deepEqual(await page.js("asked"), ["switch_music"]);
    await tabTo("other-music");
    await page.key("Enter");
    assert.deepEqual(await page.js("asked"), ["switch_music", "skip_music"]);
    await tabTo("row");
  }

  test("the music on the TV", reaches);

  test("removing a name and ending the evening, each after a question", async () => {
    const tell = (revision: number, evening: string[]) => page.js(`tell("party-changed", ${JSON.stringify({
      revision, evening, leftOver: evening.length > 0, players: [], newSongsFor: [], queue: [], requests: [], floor: { mics: [], lanes: [], mayStart: false },
      stage: { state: "Idle", song: null, loading: null, guest: null, who: { players: [] }, singers: [], canLoad: false },
    })}); 0`);
    const has = (selector: string) => page.js<boolean>(`!!document.querySelector(${JSON.stringify(selector)})`);
    const questionFits = () => page.js<boolean>(`(() => { const box = document.querySelector("dialog.question").getBoundingClientRect(); return box.left >= 0 && box.top >= 0 && box.right <= innerWidth && box.bottom <= innerHeight; })()`);
    await page.key("Escape");
    assert.equal(await has('.tv [data-do="end-evening"]'), false, "nothing to end");
    await tell(1, ["Kasia", "Ola"]);
    for (const [goal, command] of [["remove-singer", "remove_singer"], ["end-evening", "end_the_evening"]] as const) {
      await page.js("asked.length = 0; document.activeElement?.blur(); 0");
      await tabTo(goal);
      await page.key("Enter");
      assert.equal(await has("dialog.question[open]"), true);
      assert.equal(await questionFits(), true);
      await page.js("new Promise(done => setTimeout(done, 50))");
      await page.key("Enter");
      assert.equal(await has("dialog.question"), false);
      assert.deepEqual(await page.js("asked"), [], "the focus is on the answer that keeps everything");
      await page.click(`.tv [data-do="${goal}"]`);
      await page.click('dialog.question [data-do="yes"]');
      assert.equal(await has("dialog.question"), false);
      assert.deepEqual(await page.js("asked"), [command]);
    }
    await tell(2, []);
    assert.equal(await has('.tv [data-do="end-evening"], .tv-chip'), false);
  });

  test("removing a past session from the panel, with Tab and Enter", async () => {
    const past = [2, 1].map((id) => ({ id, name: null, startedAtUtc: `2026-12-1${id}T18:00:00Z`, endedAtUtc: `2026-12-1${id}T22:00:00Z`, songs: 3 }));
    const tell = (past: object[]) => page.js(`tell("sessions-changed", ${JSON.stringify({ open: null, past, hasScores: true, singers: [] })}); 0`);
    await tell(past);
    await page.click('.tv [data-do="sessions"]');
    for (let i = 0; i < 8 && (await focused()) !== "remove-session"; i++) await page.key("Tab");
    assert.equal(await focused(), "remove-session");
    await page.key("Enter");
    await page.js("new Promise(done => setTimeout(done, 50))");
    assert.equal(await focused(), "no");
    assert.equal(await page.js(`(() => { const box = document.querySelector("dialog.question").getBoundingClientRect(); return box.top >= 0 && box.bottom <= innerHeight && box.right <= innerWidth; })()`), true);
    await page.key("Tab");
    assert.equal(await focused(), "yes");
    await page.key("Enter");
    assert.deepEqual(await page.js("asked"), ["remove_session"]);
    await tell(past.slice(1));
    assert.equal(await page.js(`document.querySelectorAll('[data-do="remove-session"]').length`), 1);
    await page.key("Escape");
    assert.equal(await page.js(`!!document.querySelector("section.popover")`), false);
  });

  test("the music on the Songs page", async () => {
    await page.key("Escape");
    await page.click(".row-button");
    await page.click('.view-row [data-view="songs"]');
    await page.js("document.activeElement?.blur(); 0");
    await reaches();
  });
});
