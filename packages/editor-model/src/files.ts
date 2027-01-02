/** The editor's state from what `/api/editor-data` returns, to what `/api/save-editor` takes, and as text. */
import { DUET_HEADERS, duetHeaderLines, isBreak, notesToUltrastar, parseUltrastar, songStatus, tagsHeader } from '@uk/chart';
import type { ChartElement, HeaderEntry, RawTiming, SungBy } from '@uk/chart';
import { readCleanup, storedCleanup } from './cleanup.ts';
import type { StoredCleanup } from './cleanup.ts';
import { namesOf } from './duet.ts';
import { NOTHING, commit, gridOf, isDuetSong, msAt, refuse } from './state.ts';
import type { EditorState, Flag, Metronome, Song } from './state.ts';
import { DEFAULT_METRONOME, regridMarkers } from './timing.ts';

// ──── Headers ────

/** Headers the state has a field for; the others are kept as they are. */
const OWN_HEADERS: ReadonlySet<string> = new Set(['TITLE', 'ARTIST', 'LANGUAGE', 'TAGS', 'BPM', 'GAP', 'START', 'END',
  'DOWNBEATOFFSET', 'METRONOMEANCHOR', 'METRONOMEIG', 'METRONOMESPEED']);

const number = (value: string | undefined): number => parseFloat((value ?? '').replace(',', '.'));
const positive = (value: number): number | null => (value > 0 ? value : null);
const finite = (value: number): number | null => (Number.isFinite(value) ? value : null);

interface Headers {
  song: Song;
  /** null: not in the text. */
  bpm: number | null;
  gapMs: number | null;
  startSec: number | null;
  endMs: number | null;
  downbeatOffsetMs: number | null;
  metronome: Metronome;
  others: HeaderEntry[];
}

function readHeaders(text: string): Headers {
  const others: HeaderEntry[] = [];
  const own = new Map<string, string[]>();
  for (const line of text.split(/\r\n|\r|\n/)) {
    if (line.trim() === 'E') break;
    const colon = line.indexOf(':');
    if (!line.startsWith('#') || colon < 2) continue;
    const key = line.slice(1, colon);
    const value = line.slice(colon + 1);
    const name = key.trim().toUpperCase();
    if (OWN_HEADERS.has(name)) own.set(name, [...own.get(name) ?? [], value.trim()]);
    else others.push({ key, value });
  }
  const last = (key: string) => own.get(key)?.at(-1);
  const anchorBeat = finite(number(last('METRONOMEANCHOR')));
  const [numerator, denominator] = (last('METRONOMEIG') ?? '').split('/').map(part => parseInt(part));
  return {
    song: {
      title: last('TITLE') ?? '', artist: last('ARTIST') ?? '',
      // Some files have a line for each language
      language: (own.get('LANGUAGE') ?? []).filter(Boolean).join(', '),
      ...songStatus(own.get('TAGS')?.[0]), // the first one, as the engine reads it
    },
    bpm: positive(number(last('BPM'))),
    gapMs: finite(parseInt(last('GAP') ?? '')),
    startSec: positive(number(last('START'))),
    endMs: positive(parseInt(last('END') ?? '')),
    downbeatOffsetMs: finite(number(last('DOWNBEATOFFSET'))),
    metronome: anchorBeat === null ? DEFAULT_METRONOME : {
      anchorBeat, numerator: numerator || 4, denominator: denominator || 4, speed: positive(number(last('METRONOMESPEED'))) ?? 1,
    },
    others,
  };
}

/** START, END and the downbeat as headers, those that are set. */
function markerHeaders({ chart }: EditorState): HeaderEntry[] {
  const { startSec, endMs } = chart;
  const { anchorBeat, numerator, denominator, speed } = chart.metronome;
  const headers: [string, string | number | null][] = [
    ['START', startSec === null ? null : Number(startSec.toFixed(3))],
    ['END', endMs],
    ['DOWNBEATOFFSET', chart.downbeatOffsetMs === null ? null : Math.round(chart.downbeatOffsetMs)],
    ...(anchorBeat === null ? [] : [
      ['METRONOMEANCHOR', Number(anchorBeat.toFixed(2))], // between two beats after a GAP change
      ['METRONOMEIG', `${numerator}/${denominator}`],
      ['METRONOMESPEED', speed],
    ] satisfies [string, string | number][]),
  ];
  return headers.flatMap(([key, value]) => (value === null ? [] : [{ key, value: String(value) }]));
}

// ──── Opening ────

/** The fields of `/api/editor-data` the editor's state is made of. */
export interface EditorFile {
  ultrastar_content: string;
  bpm: number;
  gap_ms: number;
  audio_duration: number;
  syllable_timings?: readonly RawTiming[] | null;
  cleanup_segments?: readonly StoredCleanup[] | null;
  /** A range of the vocals was recorded. */
  has_vocal_splice?: boolean;
}

/** What the app keeps itself for a song: flags as `flagsJson` gives them, and the session's notes. */
export interface LocalNotes {
  flags?: string | null;
  sessionNotes?: string | null;
}

const maxId = (notes: readonly ChartElement[]): number => Math.max(-1, ...notes.map(n => n.id));

export function openChart(file: EditorFile, local: LocalNotes = {}): EditorState {
  const notes = parseUltrastar(file.ultrastar_content);
  const headers = readHeaders(file.ultrastar_content);
  const grid = { bpm: file.bpm, gapMs: file.gap_ms };
  let nextId = maxId(notes) + 1;
  const cleanup = readCleanup(file.cleanup_segments ?? [], grid, nextId, !!file.has_vocal_splice);
  nextId += cleanup.length;
  const state: EditorState = {
    chart: {
      notes, ...grid, downbeatOffsetMs: headers.downbeatOffsetMs, metronome: headers.metronome,
      startSec: headers.startSec, endMs: headers.endMs, headers: headers.others,
      rawTimings: file.syllable_timings ?? [], cleanup,
    },
    song: headers.song, songDurationSec: file.audio_duration || 0,
    flags: [], sessionNotes: local.sessionNotes ?? '', loop: null, range: null,
    activeSinger: 1, selection: NOTHING, clipboard: null, pickMode: null, aligning: false, lastProblem: null, doubts: [],
    history: { undo: [], redo: [] }, typing: null, revision: 0, saved: { revision: 0, flags: [], sessionNotes: '' },
    nextId, notice: null,
  };
  const flags = readFlags(state, local.flags);
  return {
    ...state, flags, nextId: nextId + flags.length, saved: { revision: 0, flags, sessionNotes: state.sessionNotes },
  };
}

/** Flags that aren't readable are left out. Their moment counts; their beat only if there is none. */
function readFlags(state: EditorState, json: string | null | undefined): readonly Flag[] {
  let stored: unknown;
  try {
    stored = JSON.parse(json || '{}');
  } catch {
    return [];
  }
  const list = (stored as { flags?: unknown } | null)?.flags;
  if (!Array.isArray(list)) return [];
  const flags = (list as ({ beat?: unknown; timeMs?: unknown } | null)[])
    .map(f => {
      const own = typeof f?.timeMs === 'number' ? f.timeMs : typeof f?.beat === 'number' ? msAt(state, Math.round(f.beat)) : NaN;
      return Math.max(0, own);
    })
    .filter(Number.isFinite)
    .map((timeMs, i) => ({ id: state.nextId + i, beat: 0, timeMs }));
  return regridMarkers({ flags, loop: null, range: null }, { bpm: 0, gapMs: 0 }, gridOf(state.chart)).flags;
}

/** The flags to store, in the format of the files that projects have. */
export function flagsJson(state: EditorState): string {
  return JSON.stringify({ flags: state.flags, counter: Math.max(0, ...state.flags.map(f => f.id)) });
}

// ──── Saving ────

type SavedNote =
  | { type: 'break'; startBeat: number; singer?: SungBy }
  | {
    startBeat: number; duration: number; pitch: number; syllable: string;
    isRap: boolean; isGolden: boolean; isFreestyle: boolean; singer?: SungBy;
  };

/** The arguments of `saveEditorState` after the session id. */
export interface SaveRequest {
  notes: SavedNote[];
  bpm: number;
  gapMs: number;
  extraHeaders: HeaderEntry[];
  cleanupSegments: { start_ms: number; end_ms: number; patched: boolean }[];
}

/** Title, artist, language and tags aren't in it: the engine keeps its own (`updateMetadata`, `setSongTags`). */
export function saveRequest(state: EditorState): SaveRequest {
  const { chart } = state;
  return {
    notes: chart.notes.map((n): SavedNote => {
      const singer = n.singer != null ? { singer: n.singer } : {};
      if (isBreak(n)) return { type: 'break', startBeat: n.startBeat, ...singer };
      const { startBeat, duration, pitch, syllable, isRap, isGolden, isFreestyle } = n;
      return { startBeat, duration, pitch, syllable, isRap: !!isRap, isGolden: !!isGolden, isFreestyle: !!isFreestyle, ...singer };
    }),
    bpm: chart.bpm, gapMs: chart.gapMs,
    extraHeaders: [...chart.headers, ...markerHeaders(state)],
    cleanupSegments: storedCleanup(chart.cleanup),
  };
}

/** The engine has saved `sent`, the state the request was made from. What changed since is still unsaved. */
export function markSaved(state: EditorState, sent: EditorState): EditorState {
  return { ...state, saved: { ...state.saved, revision: sent.revision } };
}

/** The app has stored the flags and session notes of `stored`. */
export function markLocalSaved(state: EditorState, stored: EditorState): EditorState {
  return { ...state, saved: { ...state.saved, flags: stored.flags, sessionNotes: stored.sessionNotes } };
}

/** The song's length, when the audio is loaded. */
export function setSongDuration(state: EditorState, songDurationSec: number): EditorState {
  return songDurationSec === state.songDurationSec ? state : { ...state, songDurationSec };
}

/** Title, artist, language, tags or draft changed and saved by the engine. */
export function setSong(state: EditorState, song: Partial<Song>): EditorState {
  return { ...state, song: { ...state.song, ...song } };
}

// ──── As text ────

/** The whole chart as Ultrastar text, for the raw text view. */
export function chartText(state: EditorState): string {
  const { chart, song } = state;
  const duet = isDuetSong(state);
  // A duet can't have a medley; the singers' names are written in both styles
  const left = (key: string) => duet && (DUET_HEADERS.has(key) || key === 'MEDLEYSTARTBEAT' || key === 'MEDLEYENDBEAT');
  const line = ({ key, value }: HeaderEntry) => `#${key}:${value}`;
  const tags = tagsHeader(song.tags, song.draft);
  return [
    `#TITLE:${song.title}`, `#ARTIST:${song.artist}`,
    ...(song.language ? [`#LANGUAGE:${song.language}`] : []),
    `#BPM:${chart.bpm}`, `#GAP:${chart.gapMs}`,
    ...markerHeaders(state).map(line),
    ...(duet ? duetHeaderLines(namesOf(state)) : []),
    ...chart.headers.filter(h => !left(h.key.trim().toUpperCase())).map(line),
    ...(tags ? [`#TAGS:${tags}`] : []),
    ...(chart.notes.length ? [notesToUltrastar(chart.notes)] : []),
    'E',
  ].join('\n');
}

/**
 * The edited text as the chart: one undo step (title, artist, language and tags aren't undone). Without
 * notes, title or artist it is refused and nothing changes. A missing #BPM, #GAP or #LANGUAGE stays as it was. Where
 * `song` changed, the engine must save it first (`updateMetadata`, `setSongTags`).
 */
export function applyChartText(state: EditorState, text: string): EditorState {
  if (text === chartText(state)) return state;
  const notes = parseUltrastar(text).map((n): ChartElement => ({ ...n, id: n.id + state.nextId }));
  if (!notes.length) return refuse(state, { code: 'noNotes' });
  const headers = readHeaders(text);
  if (!headers.song.title || !headers.song.artist) return refuse(state, { code: 'songUnnamed' });
  const from = gridOf(state.chart);
  const to = { bpm: headers.bpm ?? from.bpm, gapMs: headers.gapMs ?? from.gapMs };
  return commit(state, {
    notes, ...to, downbeatOffsetMs: headers.downbeatOffsetMs, metronome: headers.metronome,
    startSec: headers.startSec, endMs: headers.endMs, headers: headers.others,
  }, {
    nextId: maxId(notes) + 1, ...regridMarkers(state, from, to),
    song: { ...headers.song, language: headers.song.language || state.song.language },
  });
}
