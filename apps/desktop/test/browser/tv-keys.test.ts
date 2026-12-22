/** The music between songs without a mouse: Tab and Enter reach it on the TV and on the Songs page, and no letter does. */
import assert from "node:assert/strict";
import { after, before, beforeEach, describe, test } from "node:test";
import { type OpenPage, findChromium } from "../../../../packages/sofa/test/browser/chromium.ts";
import { openApp } from "./app-page.ts";

const chromium = findChromium();

describe("the music between songs, with real keys", { skip: chromium ? false : "there is no Chromium: give its path in CHROMIUM" }, () => {
  let page: OpenPage;
  before(async () => {
    page = await openApp(chromium!);
    await page.size(1920, 1080);
    await page.js(`window.asked = [];
      for (const command of ["switch_music", "skip_music", "load_song", "load_next", "transport"]) answers[command] = args => (asked.push(command), null);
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

  test("on the TV", reaches);

  test("on the Songs page", async () => {
    await page.key("Escape");
    await page.click(".row-button");
    await page.click('.view-row [data-view="songs"]');
    await page.js("document.activeElement?.blur(); 0");
    await reaches();
  });
});
