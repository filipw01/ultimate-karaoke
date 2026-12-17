/**
 * `--check-part editor`: the editor with the real engine, on copies of songs. The first songs are opened and left without
 * a change; in the last one (a draft) a note is moved, by hand and again just before the window closes. What is on the disk
 * afterwards is compared by whoever started the check (checksums, and the chart's lines).
 */

import { flush } from "solid-js";
import { mode, setMode } from "./app-state";
import { type SongRow, commands } from "./bindings";
import { all, click, expect, frame, one, picture, press, problems, round, sleep, until } from "./check-tools";
import { leaveForDj } from "./creator/editor";
import { editNeighbour, editing, neighbour } from "./creator/state";
import { rowCount, rows, songAt } from "./library/state";

const canvas = () => one<HTMLCanvasElement>(".uk-editor canvas");
const rowOf = (song: SongRow) => all(".song-row").find((row) => row.style.display !== "none" && row.textContent.includes(song.title));

async function openByDoubleClick(song: SongRow): Promise<number> {
  const start = performance.now();
  rowOf(song)?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
  await until(`${song.title} opens in the editor`, () => !!canvas(), 30_000);
  await frame();
  return round(performance.now() - start);
}

async function leave() {
  click(".uke-toolbar button", "back to the library");
  await until("the library is back", () => editing() === undefined && !one(".uk-editor"), 10_000);
}

/** Clicks on the canvas from top to bottom, in the middle of the window, until a note is chosen. */
async function chooseANote() {
  const area = canvas()!;
  // Made-up pointers cannot be captured
  area.setPointerCapture = () => {};
  const box = area.getBoundingClientRect();
  for (let x = box.left + box.width / 2; x < box.right - 20; x += 15) {
    for (let y = box.top + 30; y < box.bottom - 40; y += 6) {
      // A click beside the notes moves the playhead there: the next one must not take hold of it
      const aside = y % 12 < 6 ? 0 : 25;
      const at = { bubbles: true, clientX: x + aside, clientY: y, button: 0, pointerId: 1, isPrimary: true };
      area.dispatchEvent(new PointerEvent("pointerdown", { ...at, buttons: 1 }));
      area.dispatchEvent(new PointerEvent("pointerup", at));
      flush();
      if (all(".uke-chip").some((chip) => chip.textContent.includes("Selected notes: 1"))) return;
    }
  }
  expect("a note can be chosen", false);
}

export async function editorSteps(report: Record<string, unknown>) {
  // No models here: the first use is offered, and put off
  await sleep(2500);
  if (one(".setup")) press("Escape");
  flush();
  const songs = Array.from({ length: rowCount() }, (_, row) => songAt(row)!);
  const draft = songs.find((song) => song.isDraft)!;
  const openMs: Record<string, number> = {};
  for (const song of songs.filter((song) => !song.isDraft)) {
    openMs[song.title] = await openByDoubleClick(song);
    await sleep(1200);
    await picture(`1-${song.title}`);
    press(" ", "Space");
    await sleep(600);
    press(" ", "Space");
    await leave();
  }

  // --- A note moved by hand, saved, seen on the disk ---
  openMs[draft.title] = await openByDoubleClick(draft);
  report.openMs = openMs;
  await sleep(800);
  await chooseANote();
  await picture("2-note");
  press("ArrowUp");
  flush();
  await picture("3-moved");
  await leave();
  report.settings = (await commands.editorSetting("editor.tools.hidden")) ?? "none";

  // --- The song before and after it, and the other mode ---
  await openByDoubleClick(draft);
  const other = neighbour("previous") ? "previous" : "next";
  await editNeighbour(other);
  await until("the song beside it opens", () => editing()?.session !== undefined && editing()?.song.id !== draft.id && !!canvas(), 20_000);
  await editNeighbour(other === "next" ? "previous" : "next");
  await until("and the draft again", () => editing()?.song.id === draft.id && !!canvas(), 20_000);
  await leaveForDj();
  flush();
  expect("the DJ has the table", mode() === "dj" && !one(".uk-editor") && all(".song-row").length > 0);
  setMode("creator");
  flush();
  await until("the song is still open in the Creator", () => !!canvas(), 20_000);
  press("2", "Digit2");
  flush();
  expect("the app's keys rest while the editor is open", !one(".panel"));

  // --- Moved again, and the window is closed at once ---
  await sleep(800);
  await chooseANote();
  press("ArrowUp");
  flush();
  report.songs = rows().length;
  report.problems = problems;
  await commands.checkReport("check", JSON.stringify(report, null, 2));
  await commands.checkClose();
  await sleep(20_000);
  expect("the app saves and quits", false);
}
