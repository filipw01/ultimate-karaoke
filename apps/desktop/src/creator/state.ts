/** The Creator's state: the engine's queue, asked again and again while the engine runs, merged with the library. */

import type { ProcessingStep, Queue, QueueItem, RetryRequest } from "@uk/engine-client";
import { createEffect, createMemo, createRoot, createSignal, flush } from "solid-js";
import { attempt, say, setView, target, workshop } from "../app-state";
import { type CreatorDocument, type SongRow, commands } from "../bindings";
import { latestOnly } from "../latest";
import { changeQuery, chosenIds, query, rowCount, rowOf, rows, select, setPendingRows, songAt, sources } from "../library/state";
import { language, t } from "../texts";
import { ask, client } from "./engine";
import { got, wanted } from "./fetching";
import { startYoutubeLine } from "./youtube";
import { isSongLanguage } from "./languages";
import { type Job, type Shown, emptyRow, indexSongs, isShown, jobOf, matches, missingFor, pendingId, pendingRow, songOf, sortJobs, withWhisper } from "./jobs";

const [queue, setQueue] = createSignal<Queue>({ items: [], paused: false });
const [shown, setShown] = createSignal<Shown>("all");
const [remembered, setRemembered] = createSignal<CreatorDocument>({ language: null, unfinished: false });
/** Files on their way to the engine. */
const [adding, setAdding] = createSignal<{ done: number; of: number } | undefined>(undefined);
export { adding, queue, remembered, setShown, shown };

// --- What is open ---

export type Added = { kind: "file"; path: string; name: string } | { kind: "link"; url: string } | { kind: "song"; song: SongRow };
const [addOpen, setAddOpen] = createSignal<readonly Added[] | undefined>(undefined);
let words = "";
/** What its search field starts with. */
export const wordsToFind = () => words;
/** The dialog for new songs, with these in it already, and with these words ready to be searched for; undefined closes it. */
export function openAdd(songs: readonly Added[] | undefined, toFind = "") {
  words = toFind;
  setAddOpen(songs);
}
/** These sessions are being fixed, in the right half of the Workshop's list. */
const [fixing, setFixingNow] = createSignal<readonly string[] | undefined>(undefined);
/** The song that is open for editing; `session` is the engine's, once it has opened it. */
const [editing, setEditing] = createSignal<{ song: SongRow; session?: string } | undefined>(undefined);
const [setupOpen, setSetupOpen] = createSignal(false);
export { addOpen, editing, fixing, setSetupOpen, setupOpen };
export const closeSong = () => void setEditing(undefined);

/** The table of all songs in the place of the Workshop's list. */
export const browsing = () => target("workshop").page === "table";
export const browse = (on: boolean) => setView("workshop", { page: on ? "table" : "list" });

let cameFromTable = false;
/** Whoever comes from the table is there again afterwards. */
export function setFixing(sessions: readonly string[] | undefined) {
  if (sessions && !fixing()) cameFromTable = browsing();
  setFixingNow(sessions);
  if (sessions ? browsing() : cameFromTable) browse(!sessions);
  if (!sessions) cameFromTable = false;
}

// --- Jobs ---

export const { jobs, jobOfSong, counts } = createRoot(() => {
  const inUse = createMemo(() => queue().items.length > 0);
  const index = createMemo(() => indexSongs(inUse() ? rows() : []));
  const jobs = createMemo(() =>
    sortJobs(queue().items.map((item) => jobOf(item, client() !== undefined, songOf(item, index()), goesOn(item)))));
  const byRow = createMemo(() => new Map(jobs().map((job) => [job.song?.id ?? pendingId(job.item.id), job])));
  const counts = createMemo(() => ({
    queue: jobs().filter((job) => isShown(job, "queue")).length,
    attention: jobs().filter((job) => isShown(job, "attention")).length,
    look: jobs().filter((job) => isShown(job, "look")).length,
  }));

  // The table: songs without a folder as rows of their own, the others through the library's filter. In host mode neither.
  const pending = createMemo(() => {
    const { search, rating, language, genre, tag, sourceIds } = query();
    if (!workshop() || shown() === "drafts" || rating || language || genre || tag || sourceIds) return [];
    return jobs().filter((job) => !job.song && job.state !== "done" && isShown(job, shown()) && matches(job, search));
  });
  createEffect(() => pending().map(pendingRow), (rows) => void setPendingRows(rows));
  const filter = createMemo(() => {
    if (!workshop() || shown() === "all") return "null";
    if (shown() === "drafts") return '"Drafts"';
    return JSON.stringify({ Songs: jobs().filter((job) => job.song && isShown(job, shown())).map((job) => job.song!.id) });
  });
  // After the effects, not in them: there the new query would not be readable yet, and the old one would be asked again
  createEffect(filter, (creator) => queueMicrotask(() => void changeQuery({ creator: JSON.parse(creator) })), { defer: true });

  return { jobs, jobOfSong: (id: string | undefined) => (id === undefined ? undefined : byRow().get(id)), counts };
});

export const jobsOf = (state: Job["state"]) => jobs().filter((job) => job.state === state);

// --- Songs that wait for a download ---

/** Sessions that went on after these downloads. Asking for the same ones again, they need somebody. */
const wentOn = new Set<string>();
const needs = (item: QueueItem) => [item.id, ...missingFor(item).map((part) => part.id)].join(" ");

/** Everything the song needs was said yes to. */
function goesOn(item: QueueItem): boolean {
  const parts = missingFor(item);
  return parts.length > 0 && !wentOn.has(needs(item)) && parts.every((part) => got().has(part.id) || wanted().some((other) => other.id === part.id));
}

let going = false;

/** Queues again what has all its downloads now; the engine goes on at the step that asked. */
async function letThemGoOn() {
  const engine = client();
  const songs = queue().items.filter((item) => goesOn(item) && missingFor(item).every((part) => got().has(part.id)));
  if (going || !engine || !songs.length) return;
  going = true;
  try {
    await engine.retryQueuedSongs(songs.map((song) => song.id), {});
    setQueue(await engine.getProcessingQueue());
    flush();
  } catch (error) {
    // Then they stand under what needs attention
    console.warn(error);
  } finally {
    for (const song of songs) wentOn.add(needs(song));
    going = false;
  }
}

// --- Asking ---

const BUSY_MS = 700;
const IDLE_MS = 3000;

/** The newest answer wins; one that does not come is no news: the engine's state tells that it is gone. */
export const lookAtQueue = latestOnly(
  async () => {
    const engine = client();
    if (!engine) return;
    const next = await engine.getProcessingQueue();
    if (JSON.stringify(next) !== JSON.stringify(queue())) setQueue(next);
    flush();
    const unfinished = next.items.some((item) => item.state !== "ready" && item.state !== "failed");
    if (unfinished !== remembered().unfinished) await remember({ unfinished });
    await letThemGoOn();
  },
  () => {},
);

async function remember(change: Partial<CreatorDocument>) {
  setRemembered((now) => ({ ...now, ...change }));
  flush();
  await attempt(commands.saveCreatorDocument(remembered()));
}

/** Of a new song: the one chosen last, else the interface's. */
export function startLanguage() {
  const code = remembered().language ?? language().split("-")[0]!;
  return isSongLanguage(code) ? code : "en";
}

export const rememberLanguage = (language: string) => (language === remembered().language ? undefined : remember({ language }));

export async function startCreator() {
  setRemembered(await commands.creatorDocument());
  void startYoutubeLine();
  const look = async () => {
    await lookAtQueue();
    setTimeout(look, queue().items.some((item) => item.state !== "ready" && item.state !== "failed") ? BUSY_MS : IDLE_MS);
  };
  void look();
}

// --- What can be done with the queue ---

export async function pause(paused: boolean) {
  await ask((engine) => engine.pauseQueue(paused));
  await lookAtQueue();
}

/** Takes songs out of the queue. What they became stays where it is. */
export async function remove(sessions: readonly string[]) {
  await ask(async (engine) => {
    for (const id of sessions) await engine.removeQueuedSong(id);
  });
  await lookAtQueue();
}

export type Names = { artist: string; title: string };

/** Queues songs again; those with names of their own one by one. True: all of them were taken. */
export async function retry(sessions: readonly string[], request: RetryRequest, names: ReadonlyMap<string, Names> = new Map()): Promise<boolean> {
  const refused: string[] = [];
  const answer = await ask(async (engine) => {
    for (const id of sessions) {
      const own = names.get(id);
      if (own) await engine.retryQueuedSong(id, { ...request, ...own });
    }
    const others = sessions.filter((id) => !names.has(id));
    if (others.length) refused.push(...(await engine.retryQueuedSongs(others, request)).refused.map((song) => song.detail));
    return true;
  });
  await lookAtQueue();
  if (refused.length) say("Warning", () => t("fix.refused", refused.length), [...new Set(refused)].join("\n"));
  return answer === true && refused.length === 0;
}

/** The sources a song can be saved in. */
export const folders = () => sources().filter((source) => source.path !== null && source.enabled);

/** Tells the engine where new songs go. */
export async function saveFolder(folder: string): Promise<boolean> {
  return (await ask(async (engine) => {
    const now = await engine.getSongSettings();
    if (now.folder !== folder) await engine.saveSongSettings({ ...now, folder });
    return true;
  })) === true;
}

export type Order =
  | { kind: "file"; path: string }
  | { kind: "link"; url: string; artist: string; title: string }
  | { kind: "song"; song: SongRow };

export type Wishes = { language: string; folder: string; settings: NonNullable<RetryRequest["settings"]>; replaceDone: boolean };

/** Queues new songs one after another; a song that cannot be queued is told and does not stop the others. */
export async function queueSongs(orders: readonly Order[], { language, folder, settings: chosen, replaceDone }: Wishes) {
  const settings = withWhisper(chosen, undefined);
  setAdding({ done: 0, of: orders.length });
  const plain = Object.keys(settings).length === 0;
  const settingsWithLanguage = { ...settings, lyrics: { ...settings.lyrics, language } };
  const first = (step: ProcessingStep): RetryRequest => ({ from_step: step, settings: settingsWithLanguage });
  try {
    const songs = orders.filter((order) => order.kind === "song");
    const others = orders.filter((order) => order.kind !== "song");
    if (others.length && !(await saveFolder(folder))) return;
    for (const [i, order] of [...others, ...songs].entries()) {
      setAdding({ done: i, of: orders.length });
      if (order.kind === "file") {
        const session = await attempt(commands.uploadSong(order.path, plain ? language : null));
        if (session && !plain) await ask((engine) => engine.retryQueuedSong(session, first("separate")));
      } else if (order.kind === "link") {
        const { url, artist, title } = order;
        await ask(async (engine) => {
          if (plain) return void (await engine.queueYouTubeSong(url, artist, title, language));
          const { session_id } = await engine.newSession();
          const { from_step, settings } = first("download");
          await engine.retryQueuedSong(session_id, { from_step: from_step!, settings: { ...settings, download: { url } }, artist, title });
        });
      } else {
        await regenerate(order.song, settings, replaceDone);
      }
      void lookAtQueue();
    }
  } finally {
    setAdding(undefined);
    await lookAtQueue();
  }
}

/** A library song again, in its own folder. */
async function regenerate(song: SongRow, settings: Wishes["settings"], replaceDone: boolean) {
  const place = placeOf(song);
  if (place) await ask((engine) => engine.queueLibraryChart(place.folder, place.chart, { settings, replace_done: replaceDone }));
}

/** Where the engine finds a library song. */
export function placeOf(song: SongRow): { folder: string; chart: string } | undefined {
  const folder = sources().find((source) => source.id === song.sourceId)?.path;
  const chart = folder && song.chart ? inside(folder, song.chart) : undefined;
  return folder && chart ? { folder, chart } : undefined;
}

/** The chart's path as the engine wants it: in the folder, with forward slashes. */
export function inside(folder: string, chart: string): string | undefined {
  const start = folder.replace(/[\\/]+$/, "");
  return chart.startsWith(start) ? chart.slice(start.length + 1).replaceAll("\\", "/") : undefined;
}

// --- The chosen songs ---

export const chosenJobs = () => chosenIds().map(jobOfSong).filter((job) => job !== undefined);

/** Opens a song for editing. One that failed opens what can be done about it. */
export async function edit(song: SongRow | undefined) {
  if (!song) return;
  const job = jobOfSong(song.id);
  if (job && job.state !== "done") return void (job.state === "attention" ? setFixing([job.item.id]) : say("Info", () => t("creator.in_work", job.name)));
  const place = placeOf(song);
  if (!place) return void say("Info", () => t("creator.no_chart"));
  setEditing({ song });
  const opened = await ask((engine) => engine.openLibraryChart(place.folder, place.chart));
  flush();
  if (editing()?.song.id !== song.id) return;
  setEditing(opened && { song, session: opened.session_id });
}

/** Opens a song the engine has and the library does not know yet: it gets its row once its folder is written. */
export function openSession(session: string, { artist, title }: Names) {
  setEditing({ song: emptyRow(session, artist, title), session });
}

export type Direction = "previous" | "next";

/** The next song up or down the list, as it is filtered now, that can be opened. */
export function neighbour(direction: Direction): SongRow | undefined {
  const step = direction === "next" ? 1 : -1;
  const id = editing()?.song.id;
  const start = id === undefined ? -1 : rowOf(id);
  for (let row = start + step; start >= 0 && row >= 0 && row < rowCount(); row += step) {
    const song = songAt(row);
    const job = jobOfSong(song?.id);
    if (song && (!job || job.state === "done") && placeOf(song)) return song;
  }
  return undefined;
}

export async function editNeighbour(direction: Direction) {
  const song = neighbour(direction);
  if (!song) return closeSong();
  select(song.id);
  await edit(song);
}
