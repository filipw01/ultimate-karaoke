/** The page of windows.tsx in a browser, and what the tests do with it. */
import { join } from 'node:path';
import { openPage } from '../../../dj-panels/test/browser/chromium.ts';

export async function openWindows(chromium: string) {
  const page = await openPage(chromium, join(import.meta.dirname, 'windows.tsx'));
  const wait = (ms = 30) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const at = (selector: string) => `document.querySelector(${JSON.stringify(selector)})`;
  return {
    page, wait,
    show: async (name: string, options: object = {}, prepare = 'engine => {}') => {
      await page.js(`test.show(${JSON.stringify(name)}, ${JSON.stringify(options)}, ${prepare})`);
      await wait();
    },
    /** Since they were asked for last. */
    calls: () => page.js<string[]>('test.engine.calls.splice(0)'),
    told: () => page.js<string[]>('test.told.splice(0)'),
    count: (selector: string) => page.js<number>(`document.querySelectorAll(${JSON.stringify(selector)}).length`),
    text: (selector: string) => page.js<string | undefined>(`${at(selector)}?.textContent`),
    value: (selector: string) => page.js<string | undefined>(`${at(selector)}?.value`),
    isOff: (selector: string) => page.js<boolean>(`${at(selector)}.disabled`),
    click: async (selector: string) => {
      await page.js(`${at(selector)}?.scrollIntoView({ block: 'nearest' })`);
      await page.click(selector);
      await wait();
    },
    type: async (selector: string, words: string) => {
      await page.js(`{ const field = ${at(selector)}; field.value = ${JSON.stringify(words)}; field.dispatchEvent(new Event('input', { bubbles: true })); }`);
      await wait();
    },
    pick: async (nth: number, option: string) => {
      await page.js(`{ const field = document.querySelectorAll('select')[${nth}]; field.value = ${JSON.stringify(option)}; field.dispatchEvent(new Event('change', { bubbles: true })); }`);
      await wait();
    },
  };
}
