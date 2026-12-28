/**
 * Where things are while a song plays, in CSS pixels: the lyrics are between the lanes, as near the middle of the screen as
 * these allow, and the time is a thin line along the bottom edge (docs/ui, rule 2). Sizes follow the screen's unit.
 */
import { rowCount } from './lane.ts';
import type { RowPlan } from './rows.ts';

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
  /** The lyrics' panel between the lanes. */
  readonly lyrics: Rect;
  /** In it, one room for each voice's current line with the next one below it; and one in the middle for the same words. */
  readonly voices: readonly Rect[];
  readonly together: Rect;
  /** A duet of five and more: a panel of its own for each voice, the first one's above. */
  readonly panels?: readonly Rect[] | undefined;
  /** From the top of such a room to its line: the bar that counts down to the first word is there. */
  readonly leadIn: number;
  /** The time line at the bottom edge. */
  readonly progress: Rect;
  /** The top of the small texts above the time line, and how far in from the sides they are. */
  readonly timeTop: number;
  readonly timeSide: number;
}

/** In units. */
const LINE_UNITS = 2.15;
const NEXT_UNITS = 1.25;
/** One singer leaves much room: larger words. A duet's two voices over many lanes: smaller ones, for the notes' sake. */
const LARGE = 1.25;
const SMALL = 0.85;
const SIDE = 2.2;
const TIME_UNITS = 0.72;
const PROGRESS_UNITS = 0.26;
/** Between the last lane and the small texts at the bottom edge. */
const ABOVE_TIME = 0.4;
/** Around a voice's lines, and in the panel's sides. Above the line is the bar that counts down to its first word. */
const LINE_TOP = 0.8;
const LINE_BOTTOM = 0.35;
const LYRICS_SIDE = 1.2;
/** The first lane starts here, in shares of the height. */
const LANES_TOP = 0.045;
/** One singer's lane ends about here, so that the words are just below the middle. */
const ONE_LANE_BOTTOM = 0.56;
/** Between two lanes, and between a lane and the lyrics, in units. */
const GAP = 0.45;
/** Line heights, in text sizes. */
export const LINE_STEP = 1.15;
const NEXT_STEP = 1.3;
/** From five singers on: names and points are larger, for who stands further away, and this is between two halves. */
const PAIRS_LABEL = 1;
const PAIRS_POINTS = 1.25;
const BETWEEN_HALVES = 0.9;
const BETWEEN_VOICES = 0.3;
/** A 16:9 screen is 62.5 units wide and 35.16 high. */
const UNITS_WIDE = 62.5;
const UNITS_HIGH = 35.16;

/** One singer: lane, lyrics; two: lane, lyrics, lane; three: two, lyrics, one; four: two, lyrics, two (docs/ui, rule 2). */
export const lanesAbove = (players: number): number => Math.ceil(players / 2);

/** `voices`: how many different ones are sung. Two have each their own lines, the first nearer to the lanes above. */
export function gameLayout(width: number, height: number, players: number, voices = 1): GameLayout {
  const unit = Math.max(0, Math.min(width / UNITS_WIDE, height / UNITS_HIGH));
  const slots = voices > 1 ? 2 : 1;
  const size = unit * (slots > 1 ? (players > 2 ? SMALL : 1) : players <= 1 ? LARGE : 1);
  const lineSize = LINE_UNITS * size;
  const nextSize = NEXT_UNITS * size;
  const timeSize = TIME_UNITS * unit;
  const labelSize = 0.82 * unit;
  const progressHeight = Math.max(2, PROGRESS_UNITS * unit);
  const progress = { x: 0, y: height - progressHeight, width, height: progressHeight };
  const timeTop = height - 0.75 * timeSize - timeSize * 1.21;

  const side = SIDE * unit;
  const inner = Math.max(0, width - 2 * side);
  const gap = GAP * unit;
  const top = height * LANES_TOP;
  const bottom = timeTop - ABOVE_TIME * unit;
  const slotHeight = (LINE_TOP + LINE_BOTTOM) * size + lineSize * LINE_STEP + nextSize * NEXT_STEP;
  const lyricsHeight = slots * slotHeight;
  const above = lanesAbove(players);
  const boxHeight = Math.max(0, players === 1
    ? Math.min(height * ONE_LANE_BOTTOM, bottom - lyricsHeight - gap) - top
    : (bottom - top - lyricsHeight - gap * players) / Math.max(1, players));
  const lyricsTop = players ? top + above * (boxHeight + gap) : (height - lyricsHeight) / 2;
  const lyrics = { x: side, y: lyricsTop, width: inner, height: lyricsHeight };
  const words = (y: number): Rect =>
    ({ x: side + LYRICS_SIDE * unit, y, width: Math.max(0, inner - 2 * LYRICS_SIDE * unit), height: slotHeight });
  const boxes = Array.from({ length: players }, (_, i) => ({
    x: side, y: i < above ? top + i * (boxHeight + gap) : lyricsTop + lyricsHeight + gap + (i - above) * (boxHeight + gap),
    width: inner, height: boxHeight,
  }));
  const { lanes, rows, rowHeight, barHeight } = notesIn(boxes, unit, labelSize, players);
  return {
    width, height, unit, lineSize, nextSize, timeSize, labelSize, pointsSize: 1.05 * unit, badgeSize: labelSize,
    boxes, boxRadius: 0.7 * unit, lanes, rows, rowHeight, barHeight, barRadius: barHeight / 2,
    lyrics, voices: Array.from({ length: slots }, (_, i) => words(lyricsTop + i * slotHeight)),
    together: words(lyricsTop + (lyricsHeight - slotHeight) / 2), leadIn: LINE_TOP * size, progress,
    timeTop, timeSide: 1.2 * timeSize,
  };
}

/** The room for the notes in equally high lanes, below the name and the points. `rowsOfLanes`: so many are below each other. */
function notesIn(boxes: readonly Rect[], unit: number, labelSize: number, rowsOfLanes: number): Pick<GameLayout, 'lanes' | 'rows' | 'rowHeight' | 'barHeight'> {
  const head = 0.45 * unit + labelSize * 1.35;
  const foot = 0.5 * unit;
  const inside = 0.8 * unit;
  const lanes = boxes.map(box => ({
    x: box.x + inside, y: box.y + head, width: Math.max(0, box.width - 2 * inside), height: Math.max(0, box.height - head - foot),
  }));
  const rows = rowCount(rowsOfLanes);
  const notesHeight = Math.max(0, (boxes[0]?.height ?? 0) - head - foot);
  const few = rowsOfLanes <= 2;
  return { lanes, rows, rowHeight: notesHeight / rows, barHeight: Math.max((notesHeight / rows) * 0.8, Math.min(few ? 40 : 28, notesHeight * 0.16)) };
}

/** Five to eight singers: rows as the plan has them, all equally high. A duet's voices have a panel each. */
export function pairsLayout(width: number, height: number, plan: RowPlan, voices: number): GameLayout {
  const base = gameLayout(width, height, plan.rows, voices);
  const { unit, timeTop } = base;
  const side = SIDE * unit, inner = base.lyrics.width, gap = GAP * unit, top = height * LANES_TOP;
  const lyricsHeight = base.lyrics.height;
  const boxHeight = Math.max(0, (timeTop - ABOVE_TIME * unit - top - lyricsHeight - gap * plan.rows) / plan.rows);
  const lyricsTop = top + plan.above * (boxHeight + gap);
  const between2 = BETWEEN_HALVES * unit;
  const boxes = plan.places.map(({ row, column, of }) => {
    const wide = Math.max(0, (inner - (of - 1) * between2) / of);
    return {
      x: side + column * (wide + between2), width: wide, height: boxHeight,
      y: row < plan.above ? top + row * (boxHeight + gap) : lyricsTop + lyricsHeight + gap + (row - plan.above) * (boxHeight + gap),
    };
  });
  const labelSize = PAIRS_LABEL * unit;
  const notes = notesIn(boxes, unit, labelSize, plan.rows);
  const lyrics = { ...base.lyrics, y: lyricsTop };
  const moved = (room: Rect): Rect => ({ ...room, y: room.y - base.lyrics.y + lyricsTop });
  const between = BETWEEN_VOICES * unit, high = (lyricsHeight - between) / 2;
  const panels = voices > 1 ? [0, 1].map(i => ({ ...lyrics, y: lyricsTop + i * (high + between), height: high })) : undefined;
  return {
    ...base, ...notes, labelSize, badgeSize: labelSize, pointsSize: PAIRS_POINTS * unit, boxes, barRadius: notes.barHeight / 2, lyrics,
    voices: panels ? panels.map((panel, i) => ({ ...moved(base.voices[i]!), y: panel.y + 0.1 * unit })) : base.voices.map(moved),
    together: moved(base.together), panels,
  };
}

/** Top of the current line in a voice's room; the next one is below it. */
export const lineTop = (layout: GameLayout, room: Rect): number => room.y + layout.leadIn;

/** Top of a note's bar in its row. A bar taller than a row stays inside the lane: never over its name and points. */
export function barTop(area: Rect, layout: Pick<GameLayout, 'rowHeight' | 'barHeight'>, row: number): number {
  const centred = area.y + row * layout.rowHeight + (layout.rowHeight - layout.barHeight) / 2;
  return Math.max(area.y, Math.min(area.y + area.height - layout.barHeight, centred));
}
