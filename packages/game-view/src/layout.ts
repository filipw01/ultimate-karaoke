/**
 * Where things are while a song plays, in CSS pixels, as in docs/ui/tv-singing.html: one to four lanes share a fixed area,
 * the lyrics are below it, the time is a thin line along the bottom edge. Sizes follow the screen's unit.
 */
import { rowCount } from './lane.ts';

export interface Rect { readonly x: number; readonly y: number; readonly width: number; readonly height: number }

export interface GameLayout {
  readonly width: number;
  readonly height: number;
  /** 1.6 % of a 16:9 screen's width; on another shape, what fits. */
  readonly unit: number;
  /** Text sizes. */
  readonly lineSize: number;
  readonly nextSize: number;
  readonly timeSize: number;
  readonly labelSize: number;
  readonly pointsSize: number;
  /** The microphone's badge: its diameter. */
  readonly badgeSize: number;
  /** Top to bottom, one per lane: the lane with its name and points, and the room of its notes inside. */
  readonly boxes: readonly Rect[];
  readonly boxRadius: number;
  readonly lanes: readonly Rect[];
  readonly rows: number;
  readonly rowHeight: number;
  readonly barHeight: number;
  readonly barRadius: number;
  /** The current line with the next one below it, and the time line at the bottom edge. */
  readonly lyrics: Rect;
  readonly progress: Rect;
  /** The top of the small texts above the time line, and how far in from the sides they are. */
  readonly timeTop: number;
  readonly timeSide: number;
}

/** Of the drawing, in units: the lyrics' sizes. One constant each. */
const LINE_UNITS = 2.15;
const NEXT_UNITS = 1.25;
/** The lanes, in shares of the height. */
const LANES_TOP = 0.045;
const LANES_BOTTOM = 0.75;
/** Between two lanes, in shares of their area. */
const LANE_GAP = 0.016;
/** In units. */
const SIDE = 2.2;
const LYRICS_BOTTOM = 3.1;
const TIME_UNITS = 0.72;
const PROGRESS_UNITS = 0.26;
/** Line heights, in text sizes. */
export const LINE_STEP = 1.15;
const NEXT_STEP = 1.3;
/** A 16:9 screen is 62.5 units wide and 35.16 high. */
const UNITS_WIDE = 62.5;
const UNITS_HIGH = 35.16;

export function gameLayout(width: number, height: number, players: number): GameLayout {
  const unit = Math.max(0, Math.min(width / UNITS_WIDE, height / UNITS_HIGH));
  const lineSize = LINE_UNITS * unit;
  const nextSize = NEXT_UNITS * unit;
  const timeSize = TIME_UNITS * unit;
  const labelSize = 0.82 * unit;
  const progressHeight = Math.max(2, PROGRESS_UNITS * unit);
  const progress = { x: 0, y: height - progressHeight, width, height: progressHeight };
  const lyricsBottom = height - LYRICS_BOTTOM * unit;
  const lyricsHeight = lineSize * LINE_STEP + nextSize * NEXT_STEP;
  const lyrics = { x: 0, y: lyricsBottom - lyricsHeight, width, height: lyricsHeight };

  const count = Math.max(1, players);
  const top = height * LANES_TOP;
  const area = Math.max(0, height * LANES_BOTTOM - top);
  const gap = area * LANE_GAP;
  const boxHeight = Math.max(0, (area - gap * (count - 1)) / count);
  const side = SIDE * unit;
  const boxes = Array.from({ length: players }, (_, i) =>
    ({ x: side, y: top + i * (boxHeight + gap), width: Math.max(0, width - 2 * side), height: boxHeight }));
  // The name and the points take the top of a lane.
  const head = 0.45 * unit + labelSize * 1.35;
  const foot = 0.5 * unit;
  const inside = 0.8 * unit;
  const lanes = boxes.map(box => ({
    x: box.x + inside, y: box.y + head, width: Math.max(0, box.width - 2 * inside), height: Math.max(0, box.height - head - foot),
  }));
  const rows = rowCount(players);
  const notesHeight = Math.max(0, boxHeight - head - foot);
  const few = players <= 2;
  const barHeight = Math.max((notesHeight / rows) * 0.8, Math.min(few ? 40 : 28, notesHeight * 0.16));
  return {
    width, height, unit, lineSize, nextSize, timeSize, labelSize, pointsSize: 1.05 * unit, badgeSize: labelSize,
    boxes, boxRadius: 0.7 * unit, lanes, rows, rowHeight: notesHeight / rows,
    barHeight: barHeight, barRadius: barHeight / 2,
    lyrics, progress,
    timeTop: height - 0.75 * timeSize - timeSize * 1.21, timeSide: 1.2 * timeSize,
  };
}

/** Top of the current line, with the next one below it. */
export const lineTop = (layout: GameLayout): number => layout.lyrics.y;

/** Top of a note's bar in its row. A bar taller than a row stays inside the lane: never over its name and points. */
export function barTop(area: Rect, layout: Pick<GameLayout, 'rowHeight' | 'barHeight'>, row: number): number {
  const centred = area.y + row * layout.rowHeight + (layout.rowHeight - layout.barHeight) / 2;
  return Math.max(area.y, Math.min(area.y + area.height - layout.barHeight, centred));
}
