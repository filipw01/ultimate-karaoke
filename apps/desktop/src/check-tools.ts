/** What the self-checks share: pressing, waiting, looking. */

import { flush } from "solid-js";
import { commands } from "./bindings";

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

export const press = (key: string, code = "") =>
  (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { key, code, bubbles: true, cancelable: true }));
export const button = (text: string, where = "button") =>
  [...document.querySelectorAll<HTMLElement>(where)].find((b) => b.textContent.includes(text) || b.title.includes(text) || b.ariaLabel === text);

export const all = <E extends HTMLElement = HTMLElement>(selector: string) => [...document.querySelectorAll<E>(selector)];
export const one = <E extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<E>(selector);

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

export async function picture(name: string) {
  await painted();
  await sleep(150);
  await commands.checkPicture(name);
}
