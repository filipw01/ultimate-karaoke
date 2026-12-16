/**
 * `--check <folder>`: drives the interface as a person would, measures, takes pictures and closes the app. Every step
 * that does not come out as expected is written down; the app then ends with code 1.
 */

import { flush } from "solid-js";
import { changeSettings, chooseLanguage, panel, setMode, settings } from "./app-state";
import { type Column, commands } from "./bindings";
import { engine } from "./creator/creator";
import { COLUMNS } from "./library/columns";
import { NO_FILTERS } from "./library/filters";
import { SEARCH_ID } from "./library/library";
import { changeQuery, detailsId, marks, query, result, rows, scanning, selectedId, selectedRow, songAt, sources } from "./library/state";
import { language } from "./texts";

const problems: string[] = [];
const expect = (what: string, ok: boolean) => void (ok || problems.push(what));

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const frame = () => new Promise<number>((r) => requestAnimationFrame(r));
const painted = () => frame().then(() => new Promise<void>((r) => setTimeout(r)));

async function until(what: string, ok: () => boolean, ms = 10_000) {
  const end = performance.now() + ms;
  while (!ok() && performance.now() < end) await sleep(20);
  expect(what, ok());
}

const round = (x: number) => Math.round(x * 100) / 100;
function summary(values: number[]) {
  const s = values.toSorted((a, b) => a - b);
  const at = (q: number) => round(s[Math.min(s.length - 1, Math.floor(s.length * q))] ?? 0);
  return { n: s.length, mean: round(s.reduce((a, b) => a + b, 0) / (s.length || 1)), p50: at(0.5), p99: at(0.99), max: at(1) };
}

const press = (key: string, code = "") =>
  (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { key, code, bubbles: true, cancelable: true }));
const button = (text: string, where = "button") =>
  [...document.querySelectorAll<HTMLElement>(where)].find((b) => b.textContent.includes(text) || b.title.includes(text) || b.ariaLabel === text);

/** Scrolls by `step` px a frame, to the end and back, and looks at what is on screen after every step. */
async function scroll(scroller: HTMLElement, step: number, seconds: number) {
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
  return { fps: round((gaps.length * 1000) / (last - start)), frameMs: summary(gaps), over25ms: gaps.filter((g) => g > 25).length, scriptMs: summary(costs), blank };
}

/** From the key press to the next frame that shows the answer. */
async function type(text: string) {
  const field = document.getElementById(SEARCH_ID) as HTMLInputElement;
  const start = performance.now();
  field.value = text;
  field.dispatchEvent(new InputEvent("input", { bubbles: true }));
  await changeQuery({});
  const answered = performance.now() - start;
  await painted();
  return { text, hits: result()?.order.length ?? -1, answerMs: round(answered), paintedMs: round(performance.now() - start) };
}

export async function runCheck() {
  const report: Record<string, unknown> = {};
  try {
    await steps(report);
  } catch (error) {
    problems.push(`stopped: ${error}`);
  }
  report.problems = problems;
  await commands.checkReport("check", JSON.stringify(report, null, 2));
  await commands.checkFinish(problems.length > 0);
}

async function steps(report: Record<string, unknown>) {
  const picture = async (name: string) => {
    await painted();
    await sleep(150);
    await commands.checkPicture(name);
  };

  await until("songs are there", () => rows().length > 0 && !scanning(), 90_000);
  await sleep(1000);
  await changeSettings({ lightTheme: false });
  await chooseLanguage("en");
  const scroller = document.querySelector<HTMLElement>(".table")!;
  report.songs = rows().length;
  report.window = { width: innerWidth, height: innerHeight, scale: devicePixelRatio };
  expect("the order has every song", result()?.order.length === result()?.total);
  await picture("1-dark");

  // --- Speed ---
  const t0 = performance.now();
  await commands.songs();
  report.allRowsMs = round(performance.now() - t0);
  report.scrollSlow = await scroll(scroller, 6, 4);
  report.scrollFast = await scroll(scroller, 170, 4);
  report.scrollEveryRowNew = await scroll(scroller, 5000, 4);
  scroller.scrollTop = 0;
  const typing = [];
  for (const text of ["l", "lo", "lov", "love", "love m", "", "q", "qu", "quen", "queen", "zzzzqq", ""]) {
    typing.push(await type(text));
    await sleep(60);
  }
  report.typing = typing;
  report.typingMs = summary(typing.map((t) => t.paintedMs));
  const sorting: Record<string, number> = {};
  for (const column of (Object.keys(COLUMNS) as Column[]).filter((c) => COLUMNS[c].sorts)) {
    const start = performance.now();
    await changeQuery({ sortBy: column, descending: false });
    await painted();
    sorting[column] = round(performance.now() - start);
  }
  report.sortingMs = sorting;
  await changeQuery({ sortBy: "Artist" });

  // --- Keys ---
  press("/");
  expect("/ goes to the search", document.activeElement?.id === SEARCH_ID);
  press("ArrowDown");
  await until("↓ goes from the search to the first song", () => selectedRow() === 0 && document.activeElement?.id !== SEARCH_ID);
  for (let i = 0; i < 30; i++) press("ArrowDown"), flush();
  await sleep(100);
  expect("↓ moves the choice", selectedRow() === Math.min(30, rows().length - 1));
  const chosen = document.querySelector(".song-row.selected")?.getBoundingClientRect();
  const box = scroller.getBoundingClientRect();
  expect("the chosen song is in view", !!chosen && chosen.top >= box.top && chosen.bottom <= box.bottom + 1);

  // --- Marks and filters ---
  const song = selectedId()!;
  const was = marks().get(song)?.favourite ?? false;
  press("h");
  await until("H marks a favourite", () => marks().get(song)?.favourite === !was);
  await changeQuery({ rating: "Favourites" });
  expect("the filter finds it", (result()?.order.length ?? 0) > 0);
  expect("the chosen song stays chosen", selectedId() === song && selectedRow() >= 0);
  press("h");
  await until("H again takes the mark away", () => (marks().get(song)?.favourite ?? false) === was);
  await changeQuery(NO_FILTERS);

  const dropdown = document.querySelectorAll<HTMLElement>(".top-bar .dropdown > button")[1]!;
  dropdown.click();
  flush();
  await picture("2-language-filter");
  const option = document.querySelector<HTMLElement>('.list [role="option"]:nth-child(2)')!;
  const label = option.textContent;
  option.click();
  await changeQuery({});
  const promised = Number(/\(([\d,]+)\)$/.exec(label)?.[1]?.replace(",", ""));
  expect(`the number in the filter is right: ${label} / ${result()?.order.length}`, promised === result()?.order.length);
  await changeQuery(NO_FILTERS);

  // --- Details, menu ---
  const withCover = result()!.order.findIndex((_, row) => songAt(row)?.hasAudio);
  for (let i = selectedRow(); i > withCover; i--) press("ArrowUp"), flush();
  press("i");
  await until("I opens the details", () => detailsId() !== undefined && !!document.querySelector("dialog[open] pre"));
  await sleep(400);
  await picture("3-details");
  const image = document.querySelector<HTMLImageElement>("dialog img");
  expect("the cover is shown", !image || image.naturalWidth > 0);
  report.cover = image ? `${image.naturalWidth} × ${image.naturalHeight}` : "this song has none";
  document.querySelector("dialog")!.dispatchEvent(new Event("cancel", { cancelable: true }));
  await until("Escape closes the details", () => !document.querySelector("dialog"));
  document.querySelector(".song-row.selected")!.dispatchEvent(new MouseEvent("contextmenu", { clientX: 500, clientY: 400, bubbles: true }));
  flush();
  await picture("4-menu");
  press("Escape");
  flush();
  expect("Escape closes the menu", !document.querySelector(".menu"));

  // --- Panels, theme, language ---
  for (const [key, name] of [["1", "Layout"], ["2", "Sources"], ["7", "Settings"]] as const) {
    press(key);
    flush();
    expect(`${key} opens ${name}`, panel() === name);
    await picture(`5-${name.toLowerCase()}`);
  }
  expect("the sources have their songs", sources().reduce((sum, s) => sum + s.songs, 0) >= (result()?.total ?? 0));
  const dark = getComputedStyle(document.body).backgroundColor;
  const asked = performance.now();
  await changeSettings({ lightTheme: true });
  report.themeMs = round(performance.now() - asked);
  expect("the theme changes at once", getComputedStyle(document.body).backgroundColor !== dark);
  for (const code of ["pl", "de", "ja", "hi"]) {
    const start = performance.now();
    await chooseLanguage(code);
    flush();
    report[`language-${code}-ms`] = round(performance.now() - start);
    expect(`the language is ${code}`, language() === code && !document.body.textContent.includes("⟦"));
    await picture(`6-settings-${code}`);
  }
  press("Escape");
  await changeSettings({ columns: [...settings().columns.filter((c) => c !== "Tags" && c !== "Bpm"), "Tags", "Bpm"] });
  await chooseLanguage("pl");
  await picture("7-light-all");
  press("?");
  flush();
  await picture("8-shortcuts");
  document.querySelector("dialog")!.dispatchEvent(new Event("cancel", { cancelable: true }));
  await chooseLanguage("en");

  // --- Engine: only where there is one ---
  setMode("creator");
  flush();
  await picture("9-creator");
  if (engine()?.state === "Stopped") {
    const start = performance.now();
    button("Start", ".creator button")!.click();
    await until("the engine says that it starts", () => engine()?.state === "Starting" || engine()?.state === "Ready");
    await until("the engine runs", () => engine()?.state === "Ready" || engine()?.state === "Failed", 90_000);
    report.engineStartMs = round(performance.now() - start);
    report.engine = engine();
    expect(`the engine is ready: ${engine()?.error ?? ""}`, engine()?.state === "Ready");
    await sleep(2500);
    await picture("9-engine-ready");
    const stop = performance.now();
    button("Stop", ".creator button")!.click();
    await until("the engine stops", () => engine()?.state === "Stopped");
    report.engineStopMs = round(performance.now() - stop);
  } else {
    report.engine = engine();
  }
  setMode("dj");
  flush();
  expect("the library is where it was", query().sortBy === "Artist" && document.querySelectorAll(".song-row.selected").length === 1);
}
