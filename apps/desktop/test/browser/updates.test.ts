import assert from "node:assert/strict";
import { test } from "node:test";
import { findChromium } from "../../../../packages/sofa/test/browser/chromium.ts";
import { openApp } from "./app-page.ts";

const chromium = findChromium();
test("preview notification, release notes, session guard and stable channel", { skip: !chromium }, async () => {
  const page = await openApp(chromium!, undefined, true);
  try {
    await page.click(".toast .button");
    const text = () => page.js<string>('document.querySelector(".app-updates").innerText');
    assert.match(await text(), /New release notes/);
    const evening = (on: boolean) => page.js(`tell("party-changed", {
      revision: ${on ? 1 : 2}, evening: [], leftOver: ${on}, players: [], newSongsFor: [], queue: [], requests: [],
      floor: { mics: [], lanes: [], mayStart: false },
      stage: { state: "Idle", song: null, loading: null, guest: null, who: { players: [] }, singers: [], canLoad: false }
    }); 0`);
    await evening(true);
    assert.equal(await page.js('document.querySelector(".app-updates .go").disabled'), true);
    await evening(false);
    await page.click(".app-updates .go");
    assert.equal(await page.js("window.requested"), "0.1.0-macos.3");
    assert.match(await text(), /Finish the session/);
    await page.click(".app-updates input");
    assert.match(await text(), /No newer compatible/);
    await page.key("Escape");
    await page.click('[data-view="settings"]');
    await page.click('[data-do="about"]');
    assert.equal(await page.js('document.querySelector(".app-updates input").checked'), false);
    assert.deepEqual(page.complaints, []);
  } finally {
    await page.close();
  }
});
