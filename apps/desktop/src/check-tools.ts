/** What the self-checks share: pressing, waiting, looking. */

import { flush } from "solid-js";
import { changeSettings, chooseLanguage, settings, toasts, words } from "./app-state";
import { language, t } from "./texts";
import { commands } from "./bindings";
import { changeQuery, result } from "./library/state";

export const problems: string[] = [];
export const expect = (what: string, ok: boolean) => void (ok || problems.push(what));

export const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
export const frame = () => new Promise<number>((r) => requestAnimationFrame(r));
export const painted = () => frame().then(() => new Promise<void>((r) => setTimeout(r)));

export async function until(what: string, ok: () => boolean, ms = 10_000) {
  const end = performance.now() + ms;
  while (!ok() && performance.now() < end) await sleep(20);
  expect(what, ok());
}

export const round = (x: number) => Math.round(x * 100) / 100;
export function summary(values: number[]) {
  const s = values.toSorted((a, b) => a - b);
  const at = (q: number) => round(s[Math.min(s.length - 1, Math.floor(s.length * q))] ?? 0);
  return { n: s.length, mean: round(s.reduce((a, b) => a + b, 0) / (s.length || 1)), p50: at(0.5), p99: at(0.99), max: at(1) };
}

export const press = (key: string, code = "", ctrlKey = false) =>
  (document.activeElement ?? document.body).dispatchEvent(
    new KeyboardEvent("keydown", { key, code, ctrlKey, bubbles: true, cancelable: true }),
  );
export const button = (text: string, where = "button") =>
  [...document.querySelectorAll<HTMLElement>(where)].find(
    (b) => b.textContent.includes(text) || b.title.includes(text) || b.ariaLabel === text,
  );

export const all = <E extends HTMLElement = HTMLElement>(selector: string) => [...document.querySelectorAll<E>(selector)];
export const one = <E extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<E>(selector);

/** What of these a person sees: the TV under the game layer is there, but hidden. */
export const shown = (selector: string) =>
  all(selector).filter((element) => element.getClientRects().length > 0 && getComputedStyle(element).visibility !== "hidden");

/** The controls a person would see over a running song, by name; none is right (docs/ui, rule 3). */
export const overTheSong = () =>
  shown(".game-layer button, .game-bar, .ukd-player, .row-button, .tv-gear, .view-row, .tv-start, .tv-between").map(
    (element) => `${element.tagName.toLowerCase()}.${[...element.classList].join(".")}`,
  );

/** Clicks what a person would see; what is missing or disabled is a problem. */
export function click(selector: string | HTMLElement | undefined, what = String(selector)) {
  const element = typeof selector === "string" ? one(selector) : selector;
  const usable = !!element && !(element as HTMLButtonElement).disabled;
  expect(`can be clicked: ${what}`, usable);
  if (usable) element.click();
  flush();
}

export function fill(field: HTMLElement | null | undefined, text: string, what: string) {
  expect(`can be typed in: ${what}`, !!field);
  if (!field) return;
  (field as HTMLInputElement).value = text;
  field.dispatchEvent(new InputEvent("input", { bubbles: true }));
  flush();
}

/** `--check-part tv+pl`: every picture also in that language, as `pl-<name>`. */
let alsoIn: string | undefined;
export const pictureAlsoIn = (code: string | undefined) => void (alsoIn = code);

export async function picture(name: string) {
  await painted();
  await sleep(150);
  await commands.checkPicture(name);
  if (!alsoIn || language() === alsoIn) return;
  const back = language();
  await chooseLanguage(alsoIn);
  flush();
  await painted();
  await sleep(150);
  await commands.checkPicture(`${alsoIn}-${name}`);
  await chooseLanguage(back);
  flush();
  await painted();
}

/** Scrolls by `step` px a frame, to the end and back, and looks at what is on screen after every step. */
export async function scroll(scroller: HTMLElement, step: number, seconds: number) {
  const gaps: number[] = [];
  const costs: number[] = [];
  const max = scroller.scrollHeight - scroller.clientHeight;
  const start = await frame();
  let [last, distance, blank] = [start, 0, 0];
  while (last - start < seconds * 1000) {
    const now = await frame();
    gaps.push(now - last);
    last = now;
    const before = performance.now();
    distance = (distance + step) % (2 * max || 1);
    scroller.scrollTop = distance < max ? distance : 2 * max - distance;
    scroller.dispatchEvent(new Event("scroll"));
    flush();
    costs.push(performance.now() - before);
    const box = scroller.getBoundingClientRect();
    for (const y of [box.top + 60, box.bottom - 30]) {
      if (!document.elementFromPoint(box.left + 200, y)?.closest(".song-row")) blank++;
    }
  }
  return {
    fps: round((gaps.length * 1000) / (last - start)),
    frameMs: summary(gaps),
    over25ms: gaps.filter((g) => g > 25).length,
    scriptMs: summary(costs),
    blank,
  };
}

/** From the key press to the next frame that shows the answer. */
export async function type(text: string) {
  const field = document.querySelector<HTMLInputElement>('.uks-songs input[type="search"]')!;
  const start = performance.now();
  field.value = text;
  field.dispatchEvent(new InputEvent("input", { bubbles: true }));
  await changeQuery({});
  const answered = performance.now() - start;
  await painted();
  return { text, hits: result()?.order.length ?? -1, answerMs: round(answered), paintedMs: round(performance.now() - start) };
}

/** The row has its own strip beside work areas, including the editor where Tab moves among notes. */
export async function checkThemes(page: string, selector: string) {
  const previous = settings().lightTheme;
  for (const lightTheme of [false, true]) {
    await changeSettings({ lightTheme });
    await painted();
    const menu = one(".row-button")!;
    const content = one(selector)!;
    if (selector === ".uks-songs") {
      const songs = content.querySelector(".book")!.getBoundingClientRect();
      const queue = content.querySelector("aside")!.getBoundingClientRect();
      expect(page + " has the queue beside the library", queue.left >= songs.right && songs.height > innerHeight / 2);
    }
    const status = one(".toasts:has(.toast)");
    if (status) {
      expect(page + " notices clear of controls", status.getBoundingClientRect().top >= content.getBoundingClientRect().bottom);
      expect(page + " notices span the window", status.getBoundingClientRect().right === innerWidth);
      if (page.startsWith("pl-") && toasts().some((toast) => typeof toast.title === "function" && words(toast.title) === t("net.offline"))) {
        expect("notice follows the current language", status.textContent.includes("Jesteś offline"));
      }
    }
    expect(page + " has its own menu space", menu.getBoundingClientRect().left >= content.getBoundingClientRect().right);
    expect(page + " menu is visible", menu.offsetWidth > 0 && getComputedStyle(menu).opacity === "1");
    expect(page + " has the chosen theme", document.documentElement.dataset.theme === (lightTheme ? "light" : "dark"));
    await picture(page + (lightTheme ? "-light" : "-dark"));
  }
  await changeSettings({ lightTheme: previous });
}
