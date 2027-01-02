/**
 * The strip with the whole song: what is on the screen is a window in it, to be moved, and dragged at its edges to zoom. Places are
 * fractions of its width, 0 to 1; only `BAR` and what takes a `width` are in pixels. `drawBar` paints it.
 */
import { BOTH, chartProblems, isBreak, isDuetChart, isNote } from '@uk/chart';
import type { Singer, SungBy } from '@uk/chart';
import { beatAt, clamp, endOf, isEditable, openDoubts, rangeBeats, scrollRange } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import { ZOOM, centerOn, scrollBy, scrollTo, visibleBeats, wholeZoom } from './viewport.ts';
import type { Beats, Viewport } from './viewport.ts';

const widthOf = (range: Beats): number => Math.max(1, range.to - range.from);

export const barPlace = (beat: number, range: Beats): number => (beat - range.from) / widthOf(range);
export const barBeat = (place: number, range: Beats): number => range.from + clamp(place, 0, 1) * widthOf(range);

/** The strip was pressed beside the window: what is there comes to the middle of the view. */
export const scrollToBar = (view: Viewport, place: number, range: Beats): Viewport => centerOn(view, barBeat(place, range), range);

/** A stretch on the strip. */
export interface BarStretch {
  readonly from: number;
  readonly to: number;
}

// ──── The window ────

/** `least`: the window is never drawn narrower, so it can be held. `reach`: how near to an edge takes hold of it. */
const BAR = { least: 16, reach: 6 } as const;

/** The window in pixels on a strip that is `width` wide. */
export function barWindow(view: Viewport, range: Beats, width: number): BarStretch {
  const seen = visibleBeats(view);
  const [from, to] = [clamp(barPlace(seen.from, range), 0, 1) * width, clamp(barPlace(seen.to, range), 0, 1) * width];
  if (to - from >= BAR.least) return { from, to };
  const left = clamp((from + to - BAR.least) / 2, 0, Math.max(0, width - BAR.least));
  return { from: left, to: left + BAR.least };
}

export type BarPart = 'left' | 'right' | 'window' | 'outside';

/** What is at `x`. Inside a narrow window its edges reach less far, so its middle can still be moved. */
export function barPartAt({ from, to }: BarStretch, x: number): BarPart {
  const inside = Math.min(BAR.reach, (to - from) / 4);
  if (x >= from - BAR.reach && x <= from + inside) return 'left';
  if (x >= to - inside && x <= to + BAR.reach) return 'right';
  return x > from && x < to ? 'window' : 'outside';
}

/** The window or one of its edges dragged by a part of the strip, from how the view was before. The other edge stays. */
export function dragBar(before: Viewport, part: 'left' | 'right' | 'window', by: number, range: Beats): Viewport {
  const beats = by * widthOf(range);
  if (part === 'window') return scrollBy(before, beats * before.zoom, range);
  const { from, to } = visibleBeats(before);
  const length = part === 'left' ? to - Math.max(range.from, from + beats) : Math.min(range.to, to + beats) - from;
  const zoom = clamp(before.width / Math.max(length, 1e-6), wholeZoom(before, range), ZOOM.max);
  return scrollTo({ ...before, zoom }, part === 'left' ? to * zoom - before.width : from * zoom, range);
}

// ──── What is marked ────

export interface BarMarks {
  /** `high`: its pitch, 0 for the lowest of the song to 1 for the highest. `singer`: in a duet whose; null: a solo chart's or for both. */
  readonly notes: readonly (BarStretch & { readonly high: number; readonly singer: Singer | null })[];
  /** `singer`: only theirs; null: a solo chart's or for both. */
  readonly breaks: readonly { readonly at: number; readonly singer: Singer | null }[];
  readonly cleanup: readonly (BarStretch & { readonly recorded: boolean })[];
  readonly loop: BarStretch | null;
  /** What I and O have marked, while the loop is off. */
  readonly range: BarStretch | null;
  readonly flags: readonly number[];
  readonly problems: readonly number[];
  /** What the engine wasn't sure about, but for what is about the whole song. */
  readonly doubts: readonly BarStretch[];
  readonly gap: number;
  readonly start: number | null;
  readonly end: number | null;
}

/** Everything on the strip but the window and the playhead (`barPlace`). It only changes with the chart. */
export function barMarks(editor: EditorState): BarMarks {
  const { chart, loop, flags } = editor;
  const range = scrollRange(editor);
  const at = (beat: number) => barPlace(beat, range);
  const atMs = (ms: number) => at(beatAt(editor, ms));
  const notes = chart.notes.filter(isNote);
  const pitches = notes.map(n => n.pitch);
  const [low, high] = [Math.min(...pitches), Math.max(...pitches)];
  const duet = isDuetChart(chart.notes);
  const only = (singer: SungBy | null | undefined): Singer | null => (singer == null || singer === BOTH ? null : singer);
  const marked = loop ? null : rangeBeats(editor);
  return {
    notes: notes.map(n => ({
      from: at(n.startBeat), to: at(endOf(n)), high: high > low ? (n.pitch - low) / (high - low) : 0.5, singer: duet ? only(n.singer) : null,
    })),
    breaks: chart.notes.filter(isBreak).filter(n => isEditable(editor, n))
      .map(({ startBeat, singer }) => ({ at: at(startBeat), singer: only(singer) })),
    cleanup: chart.cleanup.map(({ startMs, endMs, recorded }) => ({ from: atMs(startMs), to: atMs(endMs), recorded })),
    loop: loop && { from: at(loop.startBeat), to: at(loop.endBeat) },
    range: marked && { from: at(marked.startBeat), to: at(marked.endBeat) },
    flags: flags.map(f => at(f.beat)),
    problems: chartProblems(chart.notes).list.map(p => at(p.beat)),
    doubts: openDoubts(editor).flatMap(({ beat, endBeat }) => (endBeat === null ? [] : { from: at(beat), to: at(endBeat) })),
    gap: at(0),
    start: chart.startSec === null ? null : atMs(chart.startSec * 1000),
    end: chart.endMs === null ? null : atMs(chart.endMs),
  };
}
