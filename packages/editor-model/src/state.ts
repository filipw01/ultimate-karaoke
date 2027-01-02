/**
 * The editor's state and what every command shares. A command is a pure function: state in, new state out. One that has
 * nothing to do returns the state it was given, so `next === state` means "nothing happened".
 */
import { beatOfMs, insideNoteOf, isBreak, isDuetChart, isNote, msOfBeat, newBreakSinger, other, sungBy } from '@uk/chart';
import type {
  ChartBreak, ChartElement, ChartNote, ChartProblem, Grid, HeaderEntry, NoteBody, RawTiming, Singer, SungBy,
} from '@uk/chart';
import type { Doubt } from '@uk/engine-client/doubt';
import type { DoubtPlace } from './doubts.ts';

/** A range of the vocals that is muted, or sung again by the user (`recorded`). */
export interface CleanupRange {
  readonly id: number;
  readonly startMs: number;
  readonly endMs: number;
  readonly recorded: boolean;
}

/** The measures the metronome counts (#METRONOMEANCHOR, #METRONOMEIG, #METRONOMESPEED). */
export interface Metronome {
  /** A beat that starts a measure; may lie between two beats. null: not set. */
  readonly anchorBeat: number | null;
  /** 3/4: numerator 3, denominator 4. */
  readonly numerator: number;
  readonly denominator: number;
  /** 2 clicks twice as often. */
  readonly speed: number;
}

/** What undo and redo bring back. */
export interface Chart {
  /** Notes and line breaks in song order. In a duet each has its `singer`. */
  readonly notes: readonly ChartElement[];
  readonly bpm: number;
  /** Where beat 0 is in the song. */
  readonly gapMs: number;
  /** #DOWNBEATOFFSET: the song's first downbeat. null: not set. */
  readonly downbeatOffsetMs: number | null;
  readonly metronome: Metronome;
  /** #START: where the game starts playing. */
  readonly startSec: number | null;
  /** #END: where it stops. */
  readonly endMs: number | null;
  /** The headers the editor has no field for, in the file's order. */
  readonly headers: readonly HeaderEntry[];
  /** The engine's timing per note; a BPM or GAP change is worked out from it. */
  readonly rawTimings: readonly RawTiming[];
  readonly cleanup: readonly CleanupRange[];
}

/** What belongs to the song and is saved apart from the chart (the engine's metadata and tags). */
export interface Song {
  readonly title: string;
  readonly artist: string;
  /** #LANGUAGE as written, "English, Italian". */
  readonly language: string;
  readonly tags: readonly string[];
  readonly draft: boolean;
}

/** A marker of the user. It stays at its moment in the song. */
export interface Flag {
  readonly id: number;
  readonly beat: number;
  readonly timeMs: number;
}

export interface Loop {
  readonly startBeat: number;
  readonly endBeat: number;
}

/** What I and O have marked. An end that is null is the song's own. It stays when the loop on it is switched off. */
export interface MarkedRange {
  readonly inBeat: number | null;
  readonly outBeat: number | null;
}

export type Selection =
  | { readonly kind: 'none' }
  /** Notes, or a line break. `primary` is the last one clicked: what a command for one note acts on. */
  | { readonly kind: 'notes'; readonly ids: ReadonlySet<number>; readonly primary: number }
  | { readonly kind: 'flag'; readonly id: number }
  | { readonly kind: 'cleanup'; readonly id: number };

/** Cut or copied notes. While there are some, the editor is in paste mode: they follow the mouse until placed. */
export interface Clipboard {
  readonly mode: 'cut' | 'copy';
  /** `startBeat` counts from the first one. */
  readonly notes: readonly NoteBody[];
  /** The notes a paste removes (cut). */
  readonly cutIds: ReadonlySet<number>;
}

/** What the next click on the canvas sets. */
export type PickMode = 'gap' | 'start' | 'end' | 'downbeat';

/** Something to tell the user about the command just run. The interface has the words. */
export type Notice =
  /** Refused: this singer already sings there. */
  | { code: 'singerBusy'; singer: Singer }
  /** Refused: the line break would cut a note of a singer it is for. */
  | { code: 'breakInsideNote' }
  /** The new line break is only for this singer, because the other one is singing there. */
  | { code: 'breakForOneSinger'; singer: Singer }
  | { code: 'bpmTooLow'; bpm: number }
  | { code: 'startAfterFirstNote' }
  | { code: 'beforeSong' }
  | { code: 'noteTooShort' }
  | { code: 'cleanupOverlap' | 'cleanupEdge' | 'cleanupTooFar' | 'cleanupMixed' }
  | { code: 'spacesFixed'; count: number }
  | { code: 'generated'; count: number }
  /** The text has no notes, or no #TITLE or #ARTIST. */
  | { code: 'noNotes' | 'songUnnamed' }
  /** The chart's problem, or the engine's doubt, now shown: `index` of `total`, counted from 1. `singer`: it is this other singer's note. */
  | { code: 'problem'; problem: ChartProblem | DoubtPlace; index: number; total: number; singer?: Singer };

export interface EditorState {
  readonly chart: Chart;
  readonly song: Song;
  /** 0 while it isn't known. */
  readonly songDurationSec: number;

  readonly flags: readonly Flag[];
  readonly sessionNotes: string;
  readonly loop: Loop | null;
  readonly range: MarkedRange | null;

  /** In a duet: whose notes can be clicked and changed, and who gets the new ones. */
  readonly activeSinger: Singer;
  readonly selection: Selection;
  readonly clipboard: Clipboard | null;
  readonly pickMode: PickMode | null;
  /** Grid alignment: the downbeat markers are shown and can be dragged (`alignGrid`). */
  readonly aligning: boolean;
  /** The problem `nextProblem` showed last. */
  readonly lastProblem: ChartProblem | DoubtPlace | null;
  /** The engine's doubts about the draft that the user hasn't dismissed (`openDoubts`). */
  readonly doubts: readonly Doubt[];

  readonly history: { readonly undo: readonly Chart[]; readonly redo: readonly Chart[] };
  /** The note whose text is being typed: one undo step until something else happens. */
  readonly typing: number | null;
  /** Counts the changes the engine has to save. */
  readonly revision: number;
  /** What was saved last (see `unsaved`). */
  readonly saved: { readonly revision: number; readonly flags: readonly Flag[]; readonly sessionNotes: string };
  /** The next free id for notes, flags and cleanup ranges. No id is used twice. */
  readonly nextId: number;
  readonly notice: Notice | null;
}

export const MAX_UNDO = 50;
export const NOTHING: Selection = { kind: 'none' };

// ──── Reading the state ────

export const gridOf = (chart: Chart): Grid => ({ bpm: chart.bpm, gapMs: chart.gapMs });
export const isDuetSong = (state: EditorState): boolean => isDuetChart(state.chart.notes);

/** A moment of the song as a beat (not rounded), and back. */
export const beatAt = (state: EditorState, ms: number): number => beatOfMs(ms, gridOf(state.chart));
export const msAt = (state: EditorState, beat: number): number => msOfBeat(beat, gridOf(state.chart));

/** Whether the user can click and change it: in a duet only what the active singer sings. */
export function isEditable(state: EditorState, element: ChartElement): boolean {
  return element.singer == null || sungBy(element, state.activeSinger);
}

/** The first and last whole beat inside the song. */
export function songBeats(state: EditorState): { first: number; last: number } {
  const duration = state.songDurationSec;
  return {
    first: Math.ceil(beatAt(state, 0)),
    last: duration > 0 ? Math.floor(beatAt(state, duration * 1000)) : Infinity,
  };
}

export const endOf = (note: ChartNote): number => note.startBeat + note.duration;

/** Into min…max; min when there is no room. */
export const clamp = (value: number, min: number, max: number): number =>
  Math.max(min, Math.min(max, value));

/** The selected notes in song order, without line breaks. */
export function selectedNotes(state: EditorState): ChartNote[] {
  const { selection } = state;
  if (selection.kind !== 'notes') return [];
  return state.chart.notes.filter(isNote).filter(n => selection.ids.has(n.id)).sort(byStart);
}

/** The note a command for one note acts on (the last one clicked). */
export function primaryNote(state: EditorState): ChartNote | null {
  const element = primaryElement(state);
  return element && isNote(element) ? element : null;
}

/** The selected line break. */
export function selectedBreak(state: EditorState): ChartBreak | null {
  const element = primaryElement(state);
  return element && isBreak(element) ? element : null;
}

function primaryElement(state: EditorState): ChartElement | null {
  const { selection } = state;
  if (selection.kind !== 'notes') return null;
  return state.chart.notes.find(n => n.id === selection.primary) ?? null;
}

/** What isn't saved yet: the chart (through the engine) and what the app keeps itself (flags, session notes). */
export function unsaved(state: EditorState): { chart: boolean; local: boolean } {
  return {
    chart: state.revision !== state.saved.revision,
    local: state.flags !== state.saved.flags || state.sessionNotes !== state.saved.sessionNotes,
  };
}

// ──── For the commands ────

export const byStart = (a: ChartNote, b: ChartNote): number => a.startBeat - b.startBeat || a.id - b.id;

/** Song order; a line break before the notes starting at its beat. */
export function inOrder(notes: readonly ChartElement[]): ChartElement[] {
  const rank = (n: ChartElement) => (isBreak(n) ? 0 : 1);
  return [...notes].sort((a, b) => a.startBeat - b.startBeat || rank(a) - rank(b));
}

export function selectIds(ids: Iterable<number>, primary?: number): Selection {
  const set = new Set(ids);
  const last = primary !== undefined && set.has(primary) ? primary : [...set].at(-1);
  return last === undefined ? NOTHING : { kind: 'notes', ids: set, primary: last };
}

/** The selection without notes that are gone. */
export function onlyExisting(selection: Selection, notes: readonly ChartElement[]): Selection {
  if (selection.kind !== 'notes') return selection;
  const existing = new Set(notes.map(n => n.id));
  const kept = [...selection.ids].filter(id => existing.has(id));
  return kept.length === selection.ids.size ? selection : selectIds(kept, selection.primary);
}

/** The state with changes that aren't part of the chart. */
export function change(state: EditorState, changes: Partial<Omit<EditorState, 'chart'>>): EditorState {
  return { ...state, typing: null, notice: null, ...changes };
}

/** Changes the engine has to save, but undo doesn't cover. */
export function changeSaved(state: EditorState, changes: Partial<Omit<EditorState, 'chart'>>): EditorState {
  return change(state, { revision: state.revision + 1, ...changes });
}

/** A refused command: only the notice. */
export function refuse(state: EditorState, notice: Notice): EditorState {
  return { ...state, notice };
}

/** The changed chart as one undo step. In a duet, new notes and line breaks get their singer. */
export function commit(
  state: EditorState, chart: Partial<Chart>,
  { selection = state.selection, ...changes }: Partial<Omit<EditorState, 'chart'>> = {},
): EditorState {
  const { notes, notice } = withSingers(chart.notes ?? state.chart.notes, state.activeSinger);
  return {
    ...changeSaved(state, {
      history: { undo: [...state.history.undo, state.chart].slice(-MAX_UNDO), redo: [] },
      selection: onlyExisting(selection, notes),
      notice,
      ...changes,
    }),
    chart: { ...state.chart, ...chart, notes },
  };
}

/** A note without a singer goes to the active one. A line break is shared, unless it lies inside the other singer's note. */
function withSingers(notes: readonly ChartElement[], active: Singer): { notes: readonly ChartElement[]; notice: Notice | null } {
  if (!isDuetChart(notes) || notes.every(n => n.singer != null)) return { notes, notice: null };
  let notice: Notice | null = null;
  const singerOf = (n: ChartElement): SungBy => {
    if (!isBreak(n)) return active;
    if (insideNoteOf(notes, n.startBeat, other(active))) notice = { code: 'breakForOneSinger', singer: active };
    return newBreakSinger(notes, n.startBeat, active);
  };
  const assigned = notes.map(n => (n.singer != null ? n : { ...n, singer: singerOf(n) }));
  return { notes: assigned, notice };
}
