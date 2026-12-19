/**
 * `--check-part editor-look` and `editor-edit`: with the real engine, on copies of songs, every song is opened and left
 * without a change, or with one note a semitone higher. `editor-import`: the same look after the projects of `old-tool/`
 * beside the songs were imported. `editor-restore`: the first kept version of every song is put back, in its details.
 * Nothing but the edited note may differ on the disk: tools/editor-check.sh compares.
 *
 * `--check-part editor`: more of the editor around it. The first songs are opened and left without
 * a change; in the last one (a draft) a note is moved, by hand and again just before the window closes. What is on the disk
 * afterwards is compared by whoever started the check (checksums, and the chart's lines).
 */

import { flush } from "solid-js";
import { view, setView } from "./app-state";
import { type SongRow, commands } from "./bindings";
import { all, click, expect, frame, one, picture, press, problems, round, sleep, until } from "./check-tools";
import { leaveWorkshop } from "./creator/editor";
import { lookAtFolder, setImportOpen } from "./creator/old-projects";
import { editNeighbour, editing, neighbour } from "./creator/state";
import { openDetails, rowCount, rows, songAt } from "./library/state";

const canvas = () => one<HTMLCanvasElement>(".uk-editor canvas");
const shownRows = () => all(".song-row").filter((row) => row.style.display !== "none");
/** Two charts of one song have the same title: then the one that stands as far down as it does in the list. */
function rowOf(song: SongRow) {
  const songs = Array.from({ length: rowCount() }, (_, row) => songAt(row)!).filter(({ title }) => title === song.title);
  const top = (row: HTMLElement) => row.getBoundingClientRect().top;
  const found = shownRows().filter((row) => row.textContent.includes(song.title)).sort((a, b) => top(a) - top(b));
  return found[songs.findIndex(({ id }) => id === song.id)];
}

async function openByDoubleClick(song: SongRow): Promise<number> {
  const start = performance.now();
  rowOf(song)?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
  await until(`${song.title} opens in the editor`, () => !!canvas(), 30_000);
  await frame();
  return round(performance.now() - start);
}

async function putOffSetup() {
  // No models here: the first use is offered, and put off
  await sleep(2500);
  if (one(".setup")) click('[data-do="later"]');
  if (one(".ukc-workshop")) click(all(".ukc-queue > .ukc-actions button").at(-1),"browse charts");
  flush();
}

/** In every song the same: opened, looked at, left; with `edit`, one note goes up. */
export async function everySong(report: Record<string, unknown>, edit: boolean) {
  await putOffSetup();
  const songs = Array.from({ length: rowCount() }, (_, row) => songAt(row)!);
  const opened: Record<string, unknown>[] = [];
  for (const song of songs) {
    const openMs = await openByDoubleClick(song);
    await sleep(1200);
    if (edit) {
      await chooseANote();
      press("ArrowUp");
      flush();
      await sleep(200);
    }
    await picture(`${edit ? "edited" : "looked"}-${song.title}`);
    opened.push({ song: `${song.artist} – ${song.title}`, session: editing()?.session, openMs });
    await leave();
    // Longer than the engine waits before it writes
    await sleep(3000);
  }
  report.opened = opened;
  expect("every chart has a session of its own", new Set(opened.map(({ session }) => session)).size === songs.length);
  expect("every song was opened", songs.length > 0 && songs.length === rows().length);
}

/** Each song's file as it was before the app wrote it. */
export async function restoreAll(report: Record<string, unknown>) {
  await putOffSetup();
  const songs = Array.from({ length: rowCount() }, (_, row) => songAt(row)!);
  report.versions = [];
  for (const song of songs) {
    openDetails(song.id);
    await until(`${song.title} has kept versions`, () => all("dialog .versions .setting").length >= 1);
    (report.versions as unknown[]).push(all("dialog .versions .setting").map((row) => row.textContent));
    await picture(`versions-${song.title}`);
    const last = () => all("dialog .versions .setting").at(-1);
    click(last()?.querySelector<HTMLElement>("button") ?? undefined, `restore ${song.title}`);
    await until("it is in the file now", () => !!last()?.textContent.includes("in the file now") && !last()!.querySelector("button"));
    openDetails(undefined);
    flush();
  }
}

/** All projects of an old data folder that can be copied. */
export async function importAll(folder: string, report: Record<string, unknown>) {
  await putOffSetup();
  setImportOpen(true);
  await until("the import opens", () => !!one("dialog.import"));
  await lookAtFolder(folder);
  await until("the projects are listed", () => all("dialog [data-project]").length > 0, 10_000);
  const about = () => all("dialog [data-project]").map((row) => `${row.dataset.project}: ${row.textContent}`);
  report.listed = about();
  await sleep(1000);
  await picture("1-import");
  click('[data-do="import"]');
  await until("they are copied", () => all("dialog.import input:not(:disabled)").length === 0 && !one("dialog.import .foot .small"), 60_000);
  report.imported = about();
  await picture("2-imported");
  one("dialog")!.dispatchEvent(new Event("cancel", { cancelable: true }));
  await sleep(4000);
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
  await putOffSetup();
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
  await leaveWorkshop("songs");
  flush();
  expect("the Songs page is visible", view() === "songs" && !one(".uk-editor") && !!one(".uks-songs"));
  setView("workshop");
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
