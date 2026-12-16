import { isBreak } from '@uk/chart';
import { openChart, selectIds } from '../src/index.ts';
import type { EditorFile, EditorState, LocalNotes } from '../src/index.ts';

/** A song with one beat every 50 ms and beat 0 at 1000 ms. In the lines `_` is a space of the text. */
export function open(
  lines: string[],
  { headers = [], local = {}, ...file }: Partial<Omit<EditorFile, 'ultrastar_content'>> & { headers?: string[]; local?: LocalNotes } = {},
): EditorState {
  const { bpm = 300, gap_ms = 1000, audio_duration = 0 } = file;
  const text = ['#TITLE:Song', '#ARTIST:Band', `#BPM:${bpm}`, `#GAP:${gap_ms}`, ...headers,
    ...lines.map(line => line.replaceAll('_', ' ')), 'E'].join('\n');
  return freeze(openChart({ ...file, ultrastar_content: text, bpm, gap_ms, audio_duration }, local));
}

/** One timing per note, as the engine gives them: the notes' own moments. */
export const timings = (state: EditorState) => state.chart.notes.filter(n => !isBreak(n))
  .map((_, i) => ({ syllable: `t${i}`, start: 0, end: 0, line_index: 0 }));

/** A command that changes what it was given fails. */
export function freeze<T>(value: T): T {
  if (typeof value === 'object' && value !== null && !Object.isFrozen(value)) {
    Object.freeze(value);
    Object.values(value).forEach(freeze);
  }
  return value;
}

/** The notes as lines like those of `open`, in a duet with the singer. */
export function show(state: EditorState): string[] {
  return state.chart.notes.map(n => {
    const singer = n.singer == null ? '' : ` /${n.singer}`;
    if (isBreak(n)) return `- ${n.startBeat}${singer}`;
    const type = n.isRap ? (n.isGolden ? 'G' : 'R') : n.isGolden ? '*' : n.isFreestyle ? 'F' : ':';
    return `${type} ${n.startBeat} ${n.duration} ${n.pitch} ${n.syllable.replaceAll(' ', '_')}${singer}`;
  });
}

/** With these notes selected; the last one is the one clicked. */
export const select = (state: EditorState, ...ids: number[]): EditorState =>
  freeze({ ...state, selection: selectIds(ids) });

export function selected(state: EditorState): number[] | string {
  const { selection } = state;
  return selection.kind === 'notes' ? [...selection.ids].sort((a, b) => a - b) : selection.kind;
}

export const primary = (state: EditorState) => (state.selection.kind === 'notes' ? state.selection.primary : null);
export const steps = (state: EditorState) => state.history.undo.length;
export const notice = (state: EditorState) => state.notice?.code ?? null;
