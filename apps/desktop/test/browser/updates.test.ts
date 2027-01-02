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

test("download size, estimate, cancellation and retry before installation", { skip: !chromium }, async () => {
  const page = await openApp(chromium!, undefined, true);
  try {
    await page.js(`
      answers.install_app_update = () => new Promise(resolve => {
        window.complete = resolve;
        tell("app-update-progress", { downloaded: 2000000, total: null, remaining_sec: null });
      });
      answers.cancel_app_update = () => window.complete("Cancelled");
      0`);
    await page.click(".toast .button");
    const text = () => page.js<string>('document.querySelector(".app-updates").innerText');
    const percent = () => page.js('document.querySelector(".app-updates [role=progressbar]").getAttribute("aria-valuenow")');
    await page.click(".app-updates .go");
    assert.match(await text(), /2.0 MB downloaded/);
    assert.equal(await percent(), null);
    await page.js('tell("app-update-progress", { downloaded: 120000000, total: 400000000, remaining_sec: 83 }); 0');
    assert.equal(await percent(), "30");
    assert.match(await text(), /120.0 of 400.0 MB/);
    assert.match(await text(), /About 1:23 left/);
    await page.click(".app-updates button");
    assert.match(await text(), /Download cancelled/);
    await page.click(".app-updates .go");
    assert.equal(await percent(), null);
    assert.doesNotMatch(await text(), /1:23|cancelled/);
    await page.js('tell("app-update-progress", null); 0');
    assert.match(await text(), /Verifying and installing/);
    assert.doesNotMatch(await text(), /Cancel download/);
    await page.key("Escape");
    assert.match(await text(), /Verifying and installing/);
    assert.deepEqual(page.complaints, []);
  } finally {
    await page.close();
  }
});

test("a development version is named as one, a release is not", { skip: !chromium }, async () => {
  for (const development of [false, true]) {
    const page = await openApp(chromium!, undefined, !development, development);
    try {
      const name = development ? "Ultimate Karaoke Dev" : "Ultimate Karaoke";
      assert.equal(await page.js('document.querySelector(".tv-kicker").textContent'), name);
      await page.click('[data-view="settings"]');
      await page.click('[data-do="about"]');
      assert.equal(await page.js('document.querySelector(".about strong").textContent'), name);
      assert.deepEqual(page.complaints, []);
    } finally {
      await page.close();
    }
  }
});
