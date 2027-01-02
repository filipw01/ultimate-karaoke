/**
 * Where things are on the canvas, in CSS pixels. Beats go to the right, pitches up. The Workshop puts the ruler above the notes
 * and lines the lyrics and waveform up underneath them.
 */
import { beatAt, clamp, endOf, gridStep, msAt, pitchRange, scrollRange, selectedNotes } from '@uk/editor-model';
import type { EditorState, Loop } from '@uk/editor-model';

export interface Point {
  readonly x: number;
  readonly y: number;
}

/** From…to, in beats. */
export interface Beats {
  readonly from: number;
  readonly to: number;
}

/** The fixed heights. */
export interface Sizes {
  /** The strip at the top with the downbeat markers; it is always there. */
  readonly markers: number;
  readonly ruler: number;
  /** Height of the lyric strip in the Workshop layout. */
  readonly workshopLyrics?: number;
  /** Free above the highest and below the lowest pitch. */
  readonly margin: number;
  readonly note: { readonly min: number; readonly max: number };
}

export interface Viewport {
  readonly width: number;
  readonly height: number;
  /** Pixels between beat 0 and the left edge. */
  readonly scrollX: number;
  /** Pixels per beat. */
  readonly zoom: number;
  /** The waveform's height; 0: hidden. */
  readonly waveform: number;
  /** What lies under the waveform in the Workshop layout: the music's track, and the strip of a folded one. Left out: nothing. */
  readonly below?: number;
  /** The pitches shown. */
  readonly pitches: { readonly min: number; readonly max: number };
  readonly sizes: Sizes;
}

export const DEFAULT_SIZES: Sizes = { markers: 14, ruler: 22, margin: 20, note: { min: 9, max: 16 } };
export const WORKSHOP_SIZES: Sizes = { ...DEFAULT_SIZES, workshopLyrics: 24 };
/** Pixels a beat. Nobody zooms out further than the whole song (`wholeZoom`); `min` only keeps the numbers sane. `close`: to work on single
 * beats. */
export const ZOOM = { min: 0.01, max: 100, start: 20, close: 40 } as const;
export const WAVEFORM = { min: 40, max: 240, step: 10, start: 60 } as const;

/** The song's start on a canvas. */
export function createViewport(
  editor: EditorState, width: number, height: number,
  { zoom = ZOOM.start, waveform = WAVEFORM.start, sizes = DEFAULT_SIZES }: Partial<Pick<Viewport, 'zoom' | 'waveform' | 'sizes'>> = {},
): Viewport {
  const view = { width, height, zoom, waveform, sizes, scrollX: -Infinity, pitches: pitchRange(editor) };
  return scrollTo(view, view.scrollX, scrollRange(editor));
}

// ──── Beats and x ────

export const beatToX = (view: Viewport, beat: number): number => beat * view.zoom - view.scrollX;
export const xToBeat = (view: Viewport, x: number): number => (x + view.scrollX) / view.zoom;

export const visibleBeats = (view: Viewport): Beats => ({ from: xToBeat(view, 0), to: xToBeat(view, view.width) });
export const middleBeat = (view: Viewport): number => xToBeat(view, view.width / 2);

/** The distance of the grid lines the pointer and the arrow keys snap to. */
export const stepOf = (editor: EditorState, view: Viewport): number => gridStep(editor.chart.bpm, view.zoom);

// ──── Pitches and y ────

/** The top of the notes. */
export const notesTop = (view: Viewport): number =>
  view.sizes.markers + (view.sizes.workshopLyrics ? view.sizes.ruler : view.waveform);
/** The bottom of the notes, the top of the ruler. */
export const rulerTop = (view: Viewport): number =>
  view.sizes.workshopLyrics ? view.sizes.markers : view.height - view.sizes.ruler;

export const waveTop = (view: Viewport): number => view.sizes.workshopLyrics ? view.height - view.waveform - (view.below ?? 0) : 0;
export const waveHeight = (view: Viewport): number => view.sizes.workshopLyrics ? view.waveform : notesTop(view);
export const notesBottom = (view: Viewport): number =>
  view.sizes.workshopLyrics ? waveTop(view) - view.sizes.workshopLyrics : rulerTop(view);
export const guideBottom = (view: Viewport): number => view.sizes.workshopLyrics ? view.height : rulerTop(view);

/** A semitone's height. */
export function rowHeight(view: Viewport): number {
  const { min, max } = view.pitches;
  return (notesBottom(view) - notesTop(view) - 2 * view.sizes.margin) / (max - min);
}

/** The middle of a pitch's row. */
export const pitchToY = (view: Viewport, pitch: number): number =>
  notesTop(view) + view.sizes.margin + (view.pitches.max - pitch) * rowHeight(view);

/** With its fraction; `Math.round` gives the row. */
export const yToPitch = (view: Viewport, y: number): number =>
  view.pitches.max - (y - notesTop(view) - view.sizes.margin) / rowHeight(view);

export function noteHeight(view: Viewport): number {
  const { min, max } = view.sizes.note;
  return clamp(Math.floor(Math.abs(rowHeight(view))) - 2, min, max);
}

// ──── Scrolling ────

/** Scrolled to a place, inside `range` (the model's `scrollRange`). */
export function scrollTo(view: Viewport, scrollX: number, range: Beats): Viewport {
  const first = range.from * view.zoom;
  const to = clamp(scrollX, first, Math.max(first, range.to * view.zoom - view.width));
  return to === view.scrollX ? view : { ...view, scrollX: to };
}

export const scrollBy = (view: Viewport, pixels: number, range: Beats): Viewport => scrollTo(view, view.scrollX + pixels, range);

/** With this beat in the middle. */
export const centerOn = (view: Viewport, beat: number, range: Beats): Viewport =>
  scrollTo(view, beat * view.zoom - view.width / 2, range);

/** Scrolled just so far that a beat is at least `padding` pixels from both edges. */
export function showBeat(view: Viewport, beat: number, range: Beats, padding = 56): Viewport {
  const x = beatToX(view, beat);
  const right = view.width - padding;
  return x < padding ? scrollBy(view, x - padding, range) : x > right ? scrollBy(view, x - right, range) : view;
}

/** The zoom that shows the whole song. */
export const wholeZoom = ({ width }: Viewport, range: Beats): number => clamp(width / Math.max(1, range.to - range.from), ZOOM.min, ZOOM.max);
export const isWhole = (view: Viewport, range: Beats): boolean => view.zoom <= wholeZoom(view, range) * 1.001;

/** The whole song. */
export const showWhole = (view: Viewport, range: Beats): Viewport => scrollTo({ ...view, zoom: wholeZoom(view, range) }, -Infinity, range);

/** From one beat to another over the whole width, with `margin` pixels free on both sides. */
export function showSpan(view: Viewport, { from, to }: Beats, range: Beats, margin = 32): Viewport {
  const room = Math.max(1, view.width - 2 * margin);
  const zoom = clamp(room / Math.max(1, to - from), wholeZoom(view, range), ZOOM.max);
  return centerOn({ ...view, zoom }, (from + to) / 2, range);
}

/** The zoom slider, 0 to 1: every step multiplies, so far out and close up can be set equally well. */
export const sliderOf = (view: Viewport, range: Beats): number => {
  const least = wholeZoom(view, range);
  return least < ZOOM.max ? clamp(Math.log(view.zoom / least) / Math.log(ZOOM.max / least), 0, 1) : 0;
};
export const zoomOfSlider = (view: Viewport, place: number, range: Beats): number => {
  const least = wholeZoom(view, range);
  return least * (ZOOM.max / least) ** clamp(place, 0, 1);
};

/** Another zoom; what is at `x` stays there. Without `x` the middle stays. */
export function zoomTo(view: Viewport, zoom: number, range: Beats, x = view.width / 2): Viewport {
  const to = clamp(zoom, wholeZoom(view, range), ZOOM.max);
  return to === view.zoom ? view : scrollTo({ ...view, zoom: to }, xToBeat(view, x) * to - x, range);
}

/** While something is dragged beyond the left or right edge: a step in that direction, longer further out. */
export function scrollAtEdge(view: Viewport, x: number, range: Beats): Viewport {
  const beyond = x < 0 ? x : Math.max(0, x - view.width);
  return beyond ? scrollBy(view, Math.sign(beyond) * Math.max(3, Math.round(28 * Math.min(2, Math.abs(beyond) / 40))), range) : view;
}

/** How the view goes along while the song plays: a page at a time, or with the playhead at 30% of the width. */
export type FollowMode = 'page' | 'steady';

/** The view for a playhead that moves. It may go past the song's end, but not while the whole song is seen. Inside the loop it stays on the loop. */
export function follow(view: Viewport, playheadBeat: number, mode: FollowMode, range: Beats, loop: Loop | null = null): Viewport {
  const x = beatToX(view, playheadBeat);
  if (isWhole(view, range) || (mode === 'page' && x >= 0 && x < view.width)) return view;
  const head = playheadBeat * view.zoom;
  const inLoop = loop !== null && playheadBeat >= loop.startBeat && playheadBeat <= loop.endBeat;
  const first = Math.max(range.from * view.zoom, inLoop ? loop.startBeat * view.zoom : -Infinity);
  const last = inLoop ? Math.max(first, loop.endBeat * view.zoom - view.width) : Infinity;
  const scrollX = clamp(mode === 'steady' ? head - view.width * 0.3 : Math.floor(head / view.width) * view.width, first, last);
  return scrollX === view.scrollX ? view : { ...view, scrollX };
}

/** After a jump: a playhead off the screen comes to a tenth of the width. */
export function showPlayhead(view: Viewport, playheadBeat: number, range: Beats): Viewport {
  const x = beatToX(view, playheadBeat);
  return x < 0 || x > view.width ? scrollTo(view, playheadBeat * view.zoom - view.width * 0.1, range) : view;
}

// ──── After a command ────

/**
 * The view after the chart changed from `before` to `after`: it shows the pitches of the notes, and after a BPM or GAP
 * change the same moment of the song. The gestures do this themselves; call it after every other command.
 */
export function settle(view: Viewport, before: EditorState, after: EditorState): Viewport {
  const { min, max } = after.chart.notes === before.chart.notes ? view.pitches : pitchRange(after);
  const fitted = min === view.pitches.min && max === view.pitches.max ? view : { ...view, pitches: { min, max } };
  const sameGrid = after.chart.bpm === before.chart.bpm && after.chart.gapMs === before.chart.gapMs;
  return sameGrid ? fitted : centerOn(fitted, beatAt(after, msAt(before, middleBeat(view))), scrollRange(after));
}

/** After an arrow key: what is selected stays on the screen. `end`: which end moved, for a note or a cleanup range. */
export function showSelection(view: Viewport, editor: EditorState, end?: 'left' | 'right'): Viewport {
  const { selection, chart } = editor;
  const range = scrollRange(editor);
  if (selection.kind === 'flag') {
    const flag = editor.flags.find(f => f.id === selection.id);
    return flag ? showBeat(view, flag.beat, range) : view;
  }
  if (selection.kind === 'cleanup') {
    const part = chart.cleanup.find(r => r.id === selection.id);
    return part ? showBeat(view, beatAt(editor, end === 'left' ? part.startMs : part.endMs), range, 12) : view;
  }
  if (selection.kind === 'none') return view;
  const notes = selectedNotes(editor);
  const [first] = notes;
  if (!first) {
    const line = chart.notes.find(n => n.id === selection.primary);
    return line ? showBeat(view, line.startBeat, range) : view;
  }
  if (end) return showBeat(view, end === 'left' ? first.startBeat : endOf(first), range, 8);
  const seen = notes.some(n => beatToX(view, n.startBeat) < view.width && beatToX(view, endOf(n)) > 0);
  return seen ? view : centerOn(view, first.startBeat, range);
}

// ──── The ruler ────

/** Seconds between two labels of the ruler. */
export function rulerStep(bpm: number, zoom: number): number {
  const pixelsPerSecond = bpm / 15 * zoom;
  return pixelsPerSecond > 700 ? 0.1 : pixelsPerSecond > 150 ? 0.5 : pixelsPerSecond > 40 ? 1 : pixelsPerSecond > 15 ? 5 : pixelsPerSecond > 5 ? 10 : pixelsPerSecond > 2 ? 30 : 60;
}

/** A moment as "1:02.500". */
export function formatTime(seconds: number): string {
  const ms = Math.round(Math.abs(seconds) * 1000);
  const rest = `${Math.floor(ms / 1000) % 60}`.padStart(2, '0');
  return `${seconds < 0 && ms ? '-' : ''}${Math.floor(ms / 60000)}:${rest}.${`${ms % 1000}`.padStart(3, '0')}`;
}

/** The same for the ruler: only as exact as its labels are apart. */
export const formatRuler = (seconds: number, step: number): string => formatTime(seconds).slice(0, step < 1 ? -2 : -4);

const NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];

/** "C4" for 60. */
export const pitchName = (pitch: number): string => `${NAMES[((pitch % 12) + 12) % 12]}${Math.floor(pitch / 12) - 1}`;

/** The pitch of "C4", "c#4", "Db4" or "60"; null for anything else. H is B, as in German and Polish. */
export function pitchOf(text: string): number | null {
  const typed = text.trim();
  const [, letter, sign, octave] = /^([a-h])([#♯b♭]?) ?(-?\d)$/i.exec(typed) ?? [];
  const natural = letter && NAMES.indexOf(letter.toUpperCase().replace('H', 'B'));
  const pitch = typeof natural === 'number' ? natural + (sign ? (/[#♯]/.test(sign) ? 1 : -1) : 0) + (Number(octave) + 1) * 12
    : /^\d+$/.test(typed) ? Number(typed) : NaN;
  return pitch >= 0 && pitch <= 127 ? pitch : null;
}
