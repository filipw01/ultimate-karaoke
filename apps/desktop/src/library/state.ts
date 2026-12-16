/** The library in the page: all rows, and for the present search their order. Rust searches and sorts; the page keeps
 * the rows as a plain array (30,000 songs do not belong in a store) and draws. */

import { createSignal, flush } from "solid-js";
import { attempt, say, settings } from "../app-state";
import { type LibraryQuery, type Mark, type QueryResult, type SongRow, type Source, commands, events } from "../bindings";
import { latestOnly } from "../latest";
import { NO_FILTERS } from "./filters";

const [rows, setRows] = createSignal<readonly SongRow[]>([]);
const [result, setResult] = createSignal<QueryResult | undefined>(undefined);
const [query, setQuery] = createSignal<LibraryQuery>({ ...NO_FILTERS, sortBy: "Artist", descending: false });
const [marks, setMarks] = createSignal<ReadonlyMap<string, Mark>>(new Map());
const [sources, setSources] = createSignal<readonly Source[]>([]);
const [selectedId, select] = createSignal<string | undefined>(undefined);
const [detailsId, openDetails] = createSignal<string | undefined>(undefined);
const [menu, setMenu] = createSignal<{ song: SongRow; x: number; y: number } | undefined>(undefined);
const [scanning, setScanning] = createSignal<{ songs: number; files: number } | undefined>(undefined);
export { detailsId, marks, menu, openDetails, query, result, rows, scanning, select, selectedId, setMenu, sources };

let revision = -1;

export const songAt = (row: number): SongRow | undefined => rows()[result()?.order[row] ?? -1];
export const songById = (id: string | undefined) => rows().find((song) => song.id === id);

/** The row the chosen song is on now, -1 if the filters leave it out. */
export function selectedRow(): number {
  const id = selectedId();
  if (id === undefined) return -1;
  const songs = rows();
  return result()?.order.findIndex((index) => songs[index]?.id === id) ?? -1;
}

const ask = latestOnly(
  async () => {
    flush();
    let answer = await commands.querySongs(query());
    while (answer.revision !== revision) {
      // Other songs than the page has: the order must not be shown with the old ones
      const next = await commands.songs();
      if (answer.revision !== next.revision) answer = await commands.querySongs(query());
      revision = next.revision;
      if (answer.revision === revision) setRows(next.rows);
    }
    setResult(answer);
    flush();
  },
  (error) => say("Warning", String(error)),
);

export function changeQuery(change: Partial<LibraryQuery>): Promise<void> {
  setQuery((now) => ({ ...now, ...change }));
  return ask();
}

/** Songs, marks or what is hidden changed. */
export const refresh = ask;

async function loadSources() {
  setSources(await commands.sources());
}

async function loadMarks() {
  setMarks(new Map((await commands.marks()).map((mark) => [mark.songId, mark])));
}

export async function startLibrary() {
  await events.libraryChanged.listen(() => void attempt(Promise.all([loadMarks(), loadSources(), ask()])));
  await events.notice.listen(({ payload }) => say(payload.kind, payload.title, payload.detail));
  await events.scanning.listen(({ payload }) => setScanning(payload.done ? undefined : payload));
  await attempt(Promise.all([loadMarks(), loadSources(), ask()]));
}

const NO_MARK = { favourite: false, broken: false, blacklisted: false, note: "" };
export const markOf = (id: string): Mark => marks().get(id) ?? { songId: id, ...NO_MARK };

export async function changeMark(id: string, change: Partial<Mark>) {
  const mark = { ...markOf(id), ...change };
  if ((await attempt(commands.setMark(mark).then(() => true))) !== true) return;
  setMarks((all) => new Map(all).set(id, mark));
  await ask();
}

export const isAvailable = (song: SongRow) => sources().find((source) => source.id === song.sourceId)?.available ?? true;
export const sourceLabel = (song: SongRow) => sources().find((source) => source.id === song.sourceId)?.label ?? song.sourceId.toUpperCase();

/** The tooltips need the settings, the filters the marks: one place asks again. */
export async function showMarked(change: { showBroken?: boolean; showBlacklisted?: boolean }, save: (c: typeof change) => Promise<void>) {
  await save(change);
  // A filter that is no longer offered must not stay set
  const { rating } = query();
  const gone = (rating === "Broken" && !settings().showBroken) || (rating === "Blacklisted" && !settings().showBlacklisted);
  await changeQuery(gone ? { rating: null } : {});
}
