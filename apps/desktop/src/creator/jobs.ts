/** The engine's queue as the Creator shows it. Pure functions: no signals, no requests. */

import type { EngineDownload, ProcessingStep, QueueItem, StepSettingsChanges } from "@uk/engine-client";
import type { SongRow } from "../bindings";

export const STEPS: readonly ProcessingStep[] = ["download", "separate", "lyrics", "tempo", "pitch", "align", "notes", "write"];

export type JobState = "queued" | "running" | "attention" | "done";

/** Why a song needs attention (plan, 6.5). It decides what is offered first. */
export type Reason = "names" | "no_lyrics" | "no_words" | "no_subtitles" | "download" | "alignment" | "not_saved" | "missing" | "other";

/** The song LRCLIB's lyrics are filed under. */
type LyricsMatch = { found: { artist: string; title: string }; same_artist: boolean; same_title: boolean };
/** How sure the engine is of a chart it wrote (creator/docs/architecture/pipeline.md, "Quality notes"). Lines count from 1. */
type Quality = {
  low_confidence: { lines: readonly { line: number; syllables: number; low: number }[] };
  lines: { long: readonly { line: number }[] };
};
/** The client's types do not have these yet. */
type NewItem = QueueItem & { downloads?: readonly EngineDownload[]; lyrics_match?: LyricsMatch | null };

/** What has to be downloaded before the song can go on. */
export const missingFor = (item: QueueItem): readonly EngineDownload[] => (item as NewItem).downloads ?? [];

/** "Artist – Title" of the lyrics, if they were found under another name than the song's. */
export function otherSong(item: QueueItem): string | undefined {
  const match = (item as NewItem).lyrics_match;
  return match && !(match.same_artist && match.same_title) ? `${match.found.artist} – ${match.found.title}` : undefined;
}

export type Job = {
  item: QueueItem;
  state: JobState;
  /** The step it is at, or failed at. */
  step: ProcessingStep | undefined;
  percent: number | undefined;
  name: string;
  /** Its row in the library, once its folder is there. */
  song: SongRow | undefined;
  reason: Reason | undefined;
  error: string | undefined;
};

const ERRORS: [RegExp, Reason][] = [
  [/^artist and title are needed/i, "names"],
  [/^no matching lyrics/i, "no_lyrics"],
  [/heard no words/i, "no_words"],
  [/no subtitles/i, "no_subtitles"],
];
const OF_STEP: Partial<Record<ProcessingStep, Reason>> = { download: "download", align: "alignment", write: "not_saved" };

export function reasonOf(step: ProcessingStep | undefined, error: string): Reason {
  return ERRORS.find(([text]) => text.test(error))?.[1] ?? (step && OF_STEP[step]) ?? "other";
}

/** The steps whose settings can help, the most likely first. */
export const HELPS: Record<Reason, readonly ProcessingStep[]> = {
  names: [],
  no_lyrics: ["lyrics"],
  no_words: ["lyrics", "separate"],
  no_subtitles: ["lyrics"],
  download: ["download"],
  alignment: ["lyrics", "align", "separate"],
  not_saved: [],
  missing: [],
  other: [],
};

/** For the step itself, where the reason says nothing. */
export const helpsFor = (job: Job): readonly ProcessingStep[] => {
  const helps = HELPS[job.reason ?? "other"];
  const look = job.reason ? undefined : lookAt(job.item);
  if (look) return look.song ? ["lyrics"] : ["lyrics", "align"];
  return helps.length || (job.reason !== "other" && job.reason !== "missing") || !job.step ? helps : [job.step];
};

export function nameOf(item: Pick<QueueItem, "artist" | "title" | "filename">): string {
  if (item.artist && item.title) return `${item.artist} – ${item.title}`;
  return item.title || item.filename.replace(/\.[^.]{2,4}$/, "");
}

/** `live`: the engine runs; without it nothing is worked on, whatever it said last. `goesOn`: what it needs is on its way. */
export function jobOf(item: QueueItem, live: boolean, song?: SongRow, goesOn = false): Job {
  const about = { item, name: nameOf(item), song };
  const failed = item.steps.find((step) => step.state === "failed");
  if (item.state === "failed") {
    const error = item.error ?? failed?.error ?? "";
    if (missingFor(item).length) {
      return { ...about, state: goesOn ? "queued" : "attention", step: failed?.step, percent: undefined, reason: "missing", error };
    }
    return { ...about, state: "attention", step: failed?.step, percent: undefined, reason: reasonOf(failed?.step, error), error };
  }
  if (item.state === "ready") {
    const error = item.autosave_error;
    if (error) return { ...about, state: "attention", step: "write", percent: undefined, reason: "not_saved", error };
    return { ...about, state: "done", step: undefined, percent: undefined, reason: undefined, error: undefined };
  }
  const running = item.state !== "waiting" && live;
  const step = item.progress?.step ?? item.steps.find((s) => s.state === "running")?.step ?? OF_STATE[item.state];
  return {
    ...about,
    state: running ? "running" : "queued",
    step: running ? step : undefined,
    percent: running ? (item.progress?.percent ?? undefined) : undefined,
    reason: undefined,
    error: undefined,
  };
}

const OF_STATE: Partial<Record<QueueItem["state"], ProcessingStep>> = { downloading: "download", separating: "separate", lyrics: "lyrics" };

/** From this share of unsure syllables on, two of three such lines move when the song is made again (twelve songs). */
const UNSURE = 0.4;

export type Look = { song: string | undefined; lines: readonly number[] };

/** What somebody should look at in a new draft: lyrics of another song, lines the engine was unsure about or that nobody can sing. */
export function lookAt(item: QueueItem): Look | undefined {
  if (item.state !== "ready" || !item.draft) return undefined;
  const quality = (item.steps.find((step) => step.step === "write") as { quality?: Quality } | undefined)?.quality;
  const unsure = quality?.low_confidence.lines.filter((line) => line.low >= UNSURE * line.syllables) ?? [];
  const lines = [...new Set([...unsure, ...(quality?.lines.long ?? [])].map(({ line }) => line))].sort((a, b) => a - b);
  const song = otherSong(item);
  return song || lines.length ? { song, lines } : undefined;
}

// --- Queue and library ---

export type SongIndex = { byChart: ReadonlyMap<string, SongRow>; bySession: ReadonlyMap<string, SongRow> };

const slashes = (path: string) => path.replaceAll("\\", "/");

export function indexSongs(songs: readonly SongRow[]): SongIndex {
  const [byChart, bySession] = [new Map<string, SongRow>(), new Map<string, SongRow>()];
  for (const song of songs) {
    if (song.creatorSession) bySession.set(song.creatorSession, song);
    if (song.chart) byChart.set(slashes(song.chart), song);
  }
  return { byChart, bySession };
}

export function songOf(item: QueueItem, index: SongIndex): SongRow | undefined {
  for (const chart of [item.song_path, item.library_chart]) {
    const song = chart && index.byChart.get(slashes(chart));
    if (song) return song;
  }
  return index.bySession.get(item.id);
}

/** In the order they are worked on. */
export function sortJobs(jobs: readonly Job[]): Job[] {
  const at = (job: Job) => job.item.queued ?? job.item.added;
  return jobs.toSorted((a, b) => Number(b.state === "running") - Number(a.state === "running") || at(a) - at(b));
}

export type Shown = "all" | "drafts" | "queue" | "attention" | "look";

export const isShown = (job: Job, shown: Shown): boolean =>
  shown === "all" ? true : shown === "look" ? job.state === "done" && lookAt(job.item) !== undefined : shown === "attention" ? job.state === "attention" : shown === "queue" ? job.state === "queued" || job.state === "running" : false;

/** A song of the queue that has no folder yet, as a row of the table. */
export function pendingRow(job: Job): SongRow {
  const { item } = job;
  return {
    id: pendingId(item.id),
    sourceId: "",
    artist: item.artist ?? "",
    title: item.title || job.name,
    year: null, language: null, genre: null, edition: null, creator: null, tags: null,
    bpm: 0, stars: 0, isDuet: false, isDraft: false, hasAudio: false, hasVideo: false, hasYoutube: false,
    chart: null, creatorSession: item.id,
  };
}

export const pendingId = (session: string) => `queue:${session}`;

/** The library's search knows nothing of these rows: the same words, simply. */
export function matches(job: Job, search: string): boolean {
  const plain = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const name = plain(job.name);
  return plain(search).split(/\s+/).every((word) => name.includes(word));
}

// --- Settings of the steps ---

export type Value = string | number | boolean;
export type StepValues = Partial<Record<ProcessingStep, Record<string, unknown>>>;

export function withSetting(changes: StepSettingsChanges, step: ProcessingStep, name: string, value: Value | undefined): StepSettingsChanges {
  const own: Record<string, unknown> = { ...(changes as StepValues)[step] };
  if (value === undefined) delete own[name];
  else own[name] = value;
  const { [step]: _, ...others } = changes as StepValues;
  return (Object.keys(own).length ? { ...others, [step]: own } : others) as StepSettingsChanges;
}

export const isEmpty = (changes: StepSettingsChanges) => Object.values(changes).every((step) => !step || Object.keys(step).length === 0);

/**
 * A source that is named starts the other lyrics settings over: what the song has of Whisper's goes along with it. The
 * times of its words need a model of the language (about 1.3 GB), and only the alignment by these words uses them.
 */
export function withWhisper(changes: StepSettingsChanges, own: StepValues | undefined): StepSettingsChanges {
  if (changes.lyrics?.source !== "whisper") return changes;
  const { model, passage_seconds } = own?.lyrics ?? {};
  const kept = Object.entries({ model, passage_seconds }).filter(([, value]) => value !== undefined && value !== null);
  const byWords = ((changes as StepValues).align?.["engine"] ?? own?.align?.["engine"]) === "legacy";
  return { ...changes, lyrics: { ...Object.fromEntries(kept), ...(!byWords && { word_times: false }), ...changes.lyrics } };
}

/** The engine's list for a song starts with everything of its setup; this is whether the song needs it. */
export function isUsed(part: EngineDownload, { separate, lyrics, pitch, align, notes }: StepValues, languages: readonly string[]): boolean {
  const byWords = align?.["engine"] === "legacy";
  const whisper = lyrics?.["source"] === "whisper";
  switch (part.in_setup ? part.id : "") {
    case "demucs": return separate?.["engine"] !== "roformer";
    case "whisper-medium": return byWords || (whisper && (lyrics?.["model"] ?? "balanced") === "balanced");
    case "words-en": return languages.includes("en") && (byWords || (whisper && lyrics?.["word_times"] !== false));
    case "aligner": return (align?.["engine"] ?? "ctc") === "ctc";
    case "fcpe": return pitch?.["engine"] !== "pyin";
    case "game": return notes?.["engine"] !== "fcpe";
    default: return true;
  }
}

/** Lyrics "from this text" without a text. */
export const lacksText = (changes: StepSettingsChanges) => changes.lyrics?.source === "text" && !changes.lyrics.text?.trim();

/** How often each step runs again in these plans: for several songs at once. */
export function countSteps(plans: readonly (readonly ProcessingStep[])[]): [ProcessingStep, number][] {
  return STEPS.map((step): [ProcessingStep, number] => [step, plans.filter((plan) => plan.includes(step)).length]).filter(([, n]) => n > 0);
}

// --- What is pasted ---

/** The YouTube videos in a text, each once. A link may stand among other words; a bare id is not a link. */
export function linksIn(text: string): string[] {
  const found = text.matchAll(/(?:https?:\/\/)?(?:www\.|m\.|music\.)?(?:youtube\.com\/(?:watch\?\S*?v=|shorts\/|live\/|embed\/)|youtu\.be\/)([\w-]{11})(?![\w-])/gi);
  return [...new Set([...found].map(([, id]) => `https://www.youtube.com/watch?v=${id}`))];
}

export const seconds = (value: number) => (value < 10 ? `${value.toFixed(1)} s` : value < 60 ? `${Math.round(value)} s` : `${Math.floor(value / 60)}:${String(Math.round(value % 60)).padStart(2, "0")} min`);
