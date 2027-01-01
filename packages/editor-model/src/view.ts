/** What the view needs from the state besides the notes. */
import { isBreak, isNote } from '@uk/chart';
import { beatAt, clamp, endOf, isEditable, msAt, selectedBreak, selectedNotes } from './state.ts';
import type { EditorState } from './state.ts';

/** The pitches to show: half an octave around the notes, two octaves at least. */
export function pitchRange(state: EditorState): { min: number; max: number } {
  const pitches = state.chart.notes.filter(isNote).map(n => n.pitch);
  if (!pitches.length) return { min: 48, max: 72 };
  const [min, max] = [Math.min(...pitches) - 6, Math.max(...pitches) + 6];
  if (max - min >= 24) return { min, max };
  const middle = (min + max) / 2;
  return { min: Math.floor(middle - 12), max: Math.ceil(middle + 12) };
}

/** The beats to scroll through: from the song's start to its end, or past the last note. */
export function scrollRange(state: EditorState): { from: number; to: number } {
  const from = beatAt(state, 0) - 2;
  const lastNote = Math.max(0, ...state.chart.notes.filter(isNote).map(endOf));
  return { from, to: Math.max(from + 100, lastNote + 50, beatAt(state, (state.songDurationSec || 60) * 1000)) };
}

/** The line that is sung at a beat, or the next one, or the last: from its first note to its last. In a duet of the active singer's. null: no notes. */
export function lineAt(state: EditorState, beat: number): { from: number; to: number } | null {
  const mine = state.chart.notes.filter(n => isEditable(state, n));
  const notes = mine.filter(isNote);
  const next = notes.find(n => endOf(n) > beat) ?? notes.at(-1);
  if (!next) return null;
  const breaks = mine.filter(isBreak).map(line => line.startBeat);
  const from = breaks.findLast(at => at <= next.startBeat) ?? -Infinity;
  const to = breaks.find(at => at > next.startBeat) ?? Infinity;
  const line = notes.filter(n => n.startBeat >= from && n.startBeat < to);
  return { from: Math.min(...line.map(n => n.startBeat)), to: Math.max(...line.map(endOf)) };
}

/** How much is played before and after what is selected. */
const AROUND_MS = 1000;

/** What "/" plays: a little more than the selection, or than the playhead's place without one. */
export function aroundSelection(state: EditorState, playheadBeat: number): { startMs: number; endMs: number } {
  const { selection, chart, flags, songDurationSec } = state;
  const notes = selectedNotes(state);
  const place = selectedBreak(state)?.startBeat ?? (selection.kind === 'flag' ? flags.find(f => f.id === selection.id)?.beat : undefined) ?? playheadBeat;
  const cleanup = selection.kind === 'cleanup' ? chart.cleanup.find(r => r.id === selection.id) : undefined;
  const from = cleanup?.startMs ?? msAt(state, notes.length ? Math.min(...notes.map(n => n.startBeat)) : place);
  const to = cleanup?.endMs ?? msAt(state, notes.length ? Math.max(...notes.map(endOf)) : place);
  return { startMs: Math.max(0, from - AROUND_MS), endMs: clamp(to + AROUND_MS, 0, songDurationSec * 1000 || Infinity) };
}
