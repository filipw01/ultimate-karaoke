/** The library in the page: all rows, and for the present search their order. Rust searches and sorts; the page keeps
 * the rows as a plain array (30,000 songs do not belong in a store) and draws. */

import { createSignal, flush } from "solid-js";
import { attempt, sayProblem, settings } from "../app-state";
import { type LibraryQuery, type Mark, type QueryResult, type SongNumbers_Serialize as SongNumbers, type SongRow, type SongSource, commands, events } from "../bindings";
import { latestOnly } from "../latest";
import { t } from "../texts";
import { NO_FILTERS } from "./filters";

const [rows, setRows] = createSignal<readonly SongRow[]>([]);
const [result, setResult] = createSignal<QueryResult | undefined>(undefined);
const [query, setQuery] = createSignal<LibraryQuery>({ ...NO_FILTERS, searchIn: "All", creator: null, sortBy: "Title", descending: false });
const [marks, setMarks] = createSignal<ReadonlyMap<string, Mark>>(new Map());
/** How often each song was sung, and the guests' stars. */
const [numbers, setNumbers] = createSignal<SongNumbers>({ plays: {}, ratings: {} });
const [sources, setSources] = createSignal<readonly SongSource[]>([]);
/** They were read: none means that there are none. */
const [sourcesKnown, setSourcesKnown] = createSignal(false);
const [selectedId, setSelectedId] = createSignal<string | undefined>(undefined);
/** More chosen songs than that one: the Creator works on several at once. */
const [alsoSelected, setAlsoSelected] = createSignal<ReadonlySet<string>>(new Set());
/** Songs the engine works on that are not in the library yet, above its rows. Only the Creator has them. */
const [pendingRows, setPendingRows] = createSignal<readonly SongRow[]>([]);
const [detailsId, openDetails] = createSignal<string | undefined>(undefined);
const [menu, setMenu] = createSignal<{ song: SongRow; x: number; y: number } | undefined>(undefined);
const [scanning, setScanning] = createSignal<{ songs: number; files: number } | undefined>(undefined);
export { detailsId, marks, menu, numbers, openDetails, pendingRows, query, result, rows, scanning, selectedId, setMenu, setPendingRows, sources, sourcesKnown };

let revision = -1;

export const rowCount = () => pendingRows().length + (result()?.order.length ?? 0);
export const songAt = (row: number): SongRow | undefined =>
  pendingRows()[row] ?? rows()[result()?.order[row - pendingRows().length] ?? -1];
export const songById = (id: string | undefined) => rows().find((song) => song.id === id);

/** The row the chosen song is on now, -1 if the filters leave it out. */
export function selectedRow(): number {
  const id = selectedId();
  if (id === undefined) return -1;
  return rowOf(id);
}

export function rowOf(id: string): number {
  const waiting = pendingRows();
  const first = waiting.findIndex((song) => song.id === id);
  if (first >= 0) return first;
  const songs = rows();
  const row = result()?.order.findIndex((index) => songs[index]?.id === id) ?? -1;
  return row < 0 ? -1 : waiting.length + row;
}

export function select(id: string | undefined) {
  setSelectedId(id);
  setAlsoSelected(new Set<string>());
}

export const isSelected = (id: string) => id === selectedId() || alsoSelected().has(id);

/** Ctrl: this song too, or no longer. Shift: all from the chosen one to this. */
export function selectMore(id: string, range: boolean) {
  const last = selectedId();
  if (last === undefined) return select(id);
  if (range) {
    const [from, to] = [rowOf(last), rowOf(id)].sort((a, b) => a - b) as [number, number];
    if (from < 0) return select(id);
    const ids = Array.from({ length: to - from + 1 }, (_, i) => songAt(from + i)!.id);
    return void setAlsoSelected(new Set(ids.filter((other) => other !== last)));
  }
  const all = new Set(alsoSelected());
  if (id === last) {
    const [next, ...others] = all;
    setSelectedId(next);
    return void setAlsoSelected(new Set(others));
  }
  if (!all.delete(id)) all.add(id);
  setAlsoSelected(all);
}

/** Chosen songs the filters leave out do not count: nothing is done to what is not seen. */
export const chosenIds = (): string[] => [selectedId(), ...alsoSelected()].filter((id) => id !== undefined && rowOf(id) >= 0) as string[];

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
  sayProblem,
);

export function changeQuery(change: Partial<LibraryQuery>): Promise<void> {
  setQuery((now) => ({ ...now, ...change }));
  return ask();
}

/** Songs, marks or what is hidden changed. */
export const refresh = ask;

async function loadSources() {
  setSources(await commands.sources());
  setSourcesKnown(true);
}

async function loadMarks() {
  setMarks(new Map((await commands.marks()).map((mark) => [mark.songId, mark])));
}

async function loadNumbers() {
  setNumbers((await commands.songNumbers()) as SongNumbers);
}

/** Songs can be in another order now. */
function numbersChanged(next: SongNumbers) {
  setNumbers(next);
  if (["Plays", "Ratings", "Liked", "Accuracy"].includes(query().sortBy)) void ask();
}

export async function startLibrary() {
  // A song that moved takes its numbers along
  await events.libraryChanged.listen(() => void attempt(Promise.all([loadMarks(), loadSources(), loadNumbers(), ask()])));
  await events.songNumbers.listen(({ payload }) => numbersChanged(payload as SongNumbers));
  await events.scanning.listen(({ payload }) => setScanning(payload.done ? undefined : payload));
  await attempt(Promise.all([loadMarks(), loadSources(), loadNumbers(), ask()]));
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
/** Why a greyed song can't be previewed, queued or loaded: its drive is away, or USDB is offline. */
export const whyUnavailable = (song: SongRow | undefined) =>
  song && !isAvailable(song) ? t(song.sourceId === "usdb" ? "library.usdb_offline" : "library.source_unreachable") : undefined;
export const sourceLabel = (song: SongRow) => sources().find((source) => source.id === song.sourceId)?.label ?? song.sourceId.toUpperCase();

/** The tooltips need the settings, the filters the marks: one place asks again. */
export async function showMarked(change: { showBroken?: boolean; showBlacklisted?: boolean }, save: (c: typeof change) => Promise<void>) {
  await save(change);
  // A filter that is no longer offered must not stay set
  const { rating } = query();
  const gone = (rating === "Broken" && !settings().showBroken) || (rating === "Blacklisted" && !settings().showBlacklisted);
  await changeQuery(gone ? { rating: null } : {});
}
