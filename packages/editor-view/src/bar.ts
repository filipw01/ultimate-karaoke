/**
 * The bar below the canvas: the whole song, with a handle for the middle of the view, so zooming doesn't move it. Places
 * are fractions of its width, 0 to 1. The app draws it.
 */
import { BOTH, chartProblems, isBreak, isDuetChart, laneStretches } from '@uk/chart';
import type { Singer } from '@uk/chart';
import { beatAt, clamp, isEditable, openDoubts, scrollRange } from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import { centerOn, middleBeat } from './viewport.ts';
import type { Beats, Viewport } from './viewport.ts';

const widthOf = (range: Beats): number => Math.max(1, range.to - range.from);

export const barPlace = (beat: number, range: Beats): number => (beat - range.from) / widthOf(range);
export const barBeat = (place: number, range: Beats): number => range.from + clamp(place, 0, 1) * widthOf(range);

/** Where the handle is. */
export const barHandle = (view: Viewport, range: Beats): number => barPlace(middleBeat(view), range);

/** The bar was pressed or the handle dragged: what is there comes to the middle of the view. */
export const scrollToBar = (view: Viewport, place: number, range: Beats): Viewport => centerOn(view, barBeat(place, range), range);

/** A stretch on the bar. */
export interface BarStretch {
  readonly from: number;
  readonly to: number;
}

export interface BarMarks {
  /** Where the notes are: one lane, in a duet one for each singer. */
  readonly lanes: readonly { readonly singer: Singer | null; readonly stretches: readonly BarStretch[] }[];
  /** `singer`: only theirs; null: a solo chart's or for both. */
  readonly breaks: readonly { readonly at: number; readonly singer: Singer | null }[];
  readonly cleanup: readonly (BarStretch & { readonly recorded: boolean })[];
  readonly loop: BarStretch | null;
  readonly flags: readonly number[];
  readonly problems: readonly number[];
  /** What the engine wasn't sure about, but for what is about the whole song. */
  readonly doubts: readonly BarStretch[];
  readonly gap: number;
  readonly start: number | null;
  readonly end: number | null;
}

/** Everything on the bar but the handle and the playhead (`barPlace`). It only changes with the chart. */
export function barMarks(editor: EditorState): BarMarks {
  const { chart, loop, flags } = editor;
  const range = scrollRange(editor);
  const at = (beat: number) => barPlace(beat, range);
  const atMs = (ms: number) => at(beatAt(editor, ms));
  const singers: readonly (Singer | null)[] = isDuetChart(chart.notes) ? [1, 2] : [null];
  return {
    lanes: singers.map(singer => ({
      singer, stretches: laneStretches(chart.notes, singer).map(([from, to]) => ({ from: at(from), to: at(to) })),
    })),
    breaks: chart.notes.filter(isBreak).filter(n => isEditable(editor, n))
      .map(({ startBeat, singer }) => ({ at: at(startBeat), singer: singer == null || singer === BOTH ? null : singer })),
    cleanup: chart.cleanup.map(({ startMs, endMs, recorded }) => ({ from: atMs(startMs), to: atMs(endMs), recorded })),
    loop: loop && { from: at(loop.startBeat), to: at(loop.endBeat) },
    flags: flags.map(f => at(f.beat)),
    problems: chartProblems(chart.notes).list.map(p => at(p.beat)),
    doubts: openDoubts(editor).flatMap(({ beat, endBeat }) => (endBeat === null ? [] : { from: at(beat), to: at(endBeat) })),
    gap: at(0),
    start: chart.startSec === null ? null : atMs(chart.startSec * 1000),
    end: chart.endMs === null ? null : atMs(chart.endMs),
  };
}
