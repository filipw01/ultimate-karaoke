/** Where things are while a song plays, in CSS pixels. Sizes follow the height of the screen. */
import { rowCount } from './lane.ts';

export interface Rect { readonly x: number; readonly y: number; readonly width: number; readonly height: number }

export interface GameLayout {
  readonly width: number;
  readonly height: number;
  /** Text sizes. */
  readonly lineSize: number;
  readonly nextSize: number;
  readonly timeSize: number;
  readonly labelSize: number;
  /** Top to bottom, one per player. */
  readonly lanes: readonly Rect[];
  readonly rows: number;
  readonly rowHeight: number;
  readonly barHeight: number;
  readonly barRadius: number;
  /** The strip of the lyrics, and the progress bar at the bottom edge below it. */
  readonly lyrics: Rect;
  readonly progress: Rect;
}

const clamp = (value: number, min: number, max: number): number => Math.min(max, Math.max(min, value));

const PROGRESS_HEIGHT = 6;
/** Between the lyrics or the times and the progress bar. */
export const ABOVE_PROGRESS = 8;
/** For the lead-in bar above the line. */
const LEAD_IN_ROOM = 22;
const LANE_SIDE = 24;
const LANE_GAP = 12;
/** Line heights, in text sizes. */
export const LINE_STEP = 1.35;
const NEXT_STEP = 1.3;

export function gameLayout(width: number, height: number, players: number): GameLayout {
  const lineSize = clamp(height * 0.058, 22, 46);
  const nextSize = lineSize * 0.55;
  const lyricsHeight = LEAD_IN_ROOM + lineSize * LINE_STEP + nextSize * NEXT_STEP + ABOVE_PROGRESS;
  const progress = { x: 0, y: height - PROGRESS_HEIGHT, width, height: PROGRESS_HEIGHT };
  const lyrics = { x: 0, y: progress.y - lyricsHeight, width, height: lyricsHeight };
  const step = lyrics.y / Math.max(1, players);
  const laneHeight = Math.max(0, step - 2 * LANE_GAP);
  const rows = rowCount(players);
  const few = players <= 2;
  return {
    width, height, lineSize, nextSize, timeSize: clamp(height * 0.022, 13, 22), labelSize: Math.max(14, laneHeight * 0.06),
    lanes: Array.from({ length: players }, (_, i) =>
      ({ x: LANE_SIDE, y: i * step + LANE_GAP, width: Math.max(0, width - 2 * LANE_SIDE), height: laneHeight })),
    rows, rowHeight: laneHeight / rows, barHeight: Math.max((laneHeight / rows) * 0.8, few ? 40 : 28), barRadius: few ? 8 : 4,
    lyrics, progress,
  };
}

/** Top of the current line, with the next one below it. */
export const lineTop = (layout: GameLayout): number =>
  layout.progress.y - ABOVE_PROGRESS - layout.nextSize * NEXT_STEP - layout.lineSize * LINE_STEP;
