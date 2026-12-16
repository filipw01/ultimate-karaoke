/** What the view needs from the state besides the notes. */
import { isNote } from '@uk/chart';
import { beatAt, endOf } from './state.ts';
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
