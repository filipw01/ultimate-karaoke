/** One player's lane: name and score, the bars with what was sung, the wrong notes, the phrase's word. */
import { isRap } from './core.ts';
import type { LyricLine, Note, PlayerColor } from './core.ts';
import { METER_BARS, burst, flareShare, goldenSparkles, noteStars, ratingAt, shimmer, tipAlpha, tipRadius } from './effects.ts';
import { PITCH_SETTLE_MS, LEAD_IN_SEC, activeLine, pitchToRow, roundHalfEven, shareAt } from './lane.ts';
import type { LanePage, NoteBox } from './lane.ts';
import type { GameLayout, Rect } from './layout.ts';
import { BASELINE, LINE_HEIGHT, SYLLABLE_SIZE, drawGlow, drawText, flareStep, pageFor, widthOf, withStars, wordImage } from './painter.ts';
import type { Painter, PlayerPaint } from './painter.ts';
import type { GameScreen } from './screen.ts';
import { segmentEnd } from './sung.ts';
import type { SungLane, SungNote } from './sung.ts';
import { msToBeats } from './timing.ts';

const BAR_FILL = { White: 'rgba(255, 255, 255, 0.18)', Black: 'rgba(0, 0, 0, 0.45)' };
const STAVE = 'rgba(255, 255, 255, 0.133)';
const UNDER_DASHES = 'rgba(0, 0, 0, 0.4)';
const SHADE = 'rgba(0, 0, 0, 0.6)';
const DASHES = [4, 4];
const NO_DASHES: number[] = [];
const BADGE_SIZE = 12;

/** The words for the ratings, with their keys in the language files. */
const RATING_KEYS: Readonly<Record<number, string>> = { 6: 'rating.great', 7: 'rating.awesome', 8: 'rating.perfect' };

/** The moment a frame shows. */
export interface Moment {
  /** Display time and its beat. */
  readonly sec: number;
  readonly beat: number;
  readonly speed: number;
}

export function drawLane(
  painter: Painter, screen: GameScreen, layout: GameLayout, index: number, moment: Moment, showPlayhead: boolean, t: (key: string) => string,
): void {
  const song = screen.song!;
  const lane = song.lanes[index]!;
  const { bpm } = song.info;
  const sungBeat = moment.beat - msToBeats(bpm, lane.info.micDelayMs * moment.speed);
  // The phrase stays until the microphone has told all of it.
  const extend = moment.beat - sungBeat + msToBeats(bpm, PITCH_SETTLE_MS);
  const line = activeLine(lane.track, moment.beat, extend, msToBeats(bpm, LEAD_IN_SEC * 1000));
  const area = layout.lanes[index]!;
  const paint = painter.players[lane.info.color];
  if (line) drawPhrase(painter, screen, layout, index, moment, line, sungBeat, showPlayhead);
  // Also in an empty lane, after the last phrase or in a long pause. Ultrastar DJ cuts the word off there.
  drawRating(painter, screen, area, lane, paint, moment.sec, t);
}

function drawPhrase(
  painter: Painter, screen: GameScreen, layout: GameLayout, index: number, moment: Moment, line: LyricLine, sungBeat: number, showPlayhead: boolean,
): void {
  const { ctx } = painter;
  const song = screen.song!;
  const lane = song.lanes[index]!;
  const area = layout.lanes[index]!;
  const paint = painter.players[lane.info.color];
  const page = pageFor(painter, index, line, layout.rows, screen.hiding);
  drawLabel(painter, area, layout.labelSize, paint, lane, song.meters[index]!);
  if (!screen.settings.hideGridLines) {
    ctx.fillStyle = STAVE;
    for (let row = 0; row < layout.rows; row += 2) ctx.fillRect(area.x, Math.round(area.y + (row + 0.5) * layout.rowHeight), area.width, 1);
  }
  const view: View = { painter, layout, area, page, lane, paint, screen, sec: moment.sec, sungBeat };
  for (const box of page.boxes) drawNote(view, box);
  for (const box of page.boxes) if (isFilled(box.note)) drawWrong(view, box.note);
  if (showPlayhead && moment.beat >= page.startBeat && moment.beat <= page.startBeat + page.beats) {
    ctx.fillStyle = painter.theme.text;
    ctx.fillRect(area.x + area.width * shareAt(page, moment.beat) - 1, area.y, 2, area.height);
  }
}

interface View {
  readonly painter: Painter;
  readonly layout: GameLayout;
  readonly area: Rect;
  readonly page: LanePage;
  readonly lane: SungLane;
  readonly paint: PlayerPaint;
  readonly screen: GameScreen;
  readonly sec: number;
  readonly sungBeat: number;
}

const NOT_SUNG: SungNote = { segments: [], perfect: false, correctSinceSec: null, hitAtSec: null };

/** Rap shows a hit by its border, since any voice is right. Freestyle has no score. */
const isFilled = (note: Note): boolean => note.type === 'Normal' || note.type === 'Golden';

const beatX = ({ area, page }: View, beat: number): number => area.x + area.width * shareAt(page, beat);
const rowTop = ({ area, layout }: View, row: number): number => area.y + row * layout.rowHeight + (layout.rowHeight - layout.barHeight) / 2;

function drawLabel(painter: Painter, area: Rect, size: number, paint: PlayerPaint, lane: SungLane, meter: readonly number[]): void {
  const { ctx } = painter;
  const top = area.y - 4;
  const baseline = top + size * BASELINE;
  const width = Math.max(2, size * 0.13);
  const step = width * 1.7;
  // The meter first: behind the score it would move with every digit.
  ctx.fillStyle = paint.color;
  ctx.beginPath();
  for (let i = 0; i < METER_BARS; i++) {
    const height = Math.max(width, size * 0.72 * meter[i]!);
    ctx.roundRect(area.x + i * step, baseline - height, width, height, width / 2);
  }
  ctx.fill();
  drawText(painter, `${lane.info.name}   ${lane.score}`, area.x + METER_BARS * step - width * 0.7 + size * 0.5, top, size, 700, paint.color);
}

function drawNote(view: View, box: NoteBox): void {
  const { painter, layout, area, lane, paint, screen, sec, sungBeat } = view;
  const { ctx } = painter;
  const { note } = box;
  const plain = screen.settings.reduceEffects;
  const sung = lane.notes.get(note) ?? NOT_SUNG;
  const bar: Rect = { x: area.x + area.width * box.x, y: rowTop(view, box.row), width: Math.max(3, area.width * box.width), height: layout.barHeight };
  drawBar(view, note, sung, bar);

  if (isFilled(note) && sung.segments.some(s => s.correct)) {
    ctx.save();
    ctx.beginPath();
    ctx.roundRect(bar.x, bar.y, bar.width, bar.height, layout.barRadius);
    ctx.clip();
    ctx.fillStyle = note.type === 'Golden' ? painter.shades.goldenSung : paint.sung;
    for (const segment of sung.segments) {
      if (!segment.correct) continue;
      const x = beatX(view, segment.from);
      ctx.fillRect(x, bar.y, Math.max(2, beatX(view, segmentEnd(segment, sungBeat)) - x), bar.height);
    }
    ctx.restore();
    if (note.type === 'Golden' && !plain) drawSparkles(view, note, sung, bar);
  }

  if (box.label && bar.width > box.labelWidth + 6) {
    const middle = bar.x + bar.width / 2;
    const top = bar.y + (bar.height - SYLLABLE_SIZE * LINE_HEIGHT) / 2;
    drawText(painter, box.label, middle, top + 1, SYLLABLE_SIZE, 600, SHADE, 'center');
    drawText(painter, box.label, middle, top, SYLLABLE_SIZE, 600, painter.theme.text, 'center');
  }
  drawBadge(painter, note, sung, bar);
  if (!plain && sung.perfect && sungBeat >= note.startBeat + note.lengthBeats) {
    withStars(painter, painter.stars.white, put => noteStars(bar, sec, note.startBeat, isRap(note), put));
  }
}

function drawBar(view: View, note: Note, sung: SungNote, bar: Rect): void {
  const { painter, layout, paint, screen, sec } = view;
  const { ctx, shades } = painter;
  const plain = screen.settings.reduceEffects;
  const outline = (color: string, width: number, dashes = NO_DASHES) => {
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    if (dashes.length) ctx.setLineDash(dashes);
    ctx.stroke();
    if (dashes.length) ctx.setLineDash(NO_DASHES);
  };
  const shape = (fill: string) => {
    ctx.beginPath();
    ctx.roundRect(bar.x, bar.y, bar.width, bar.height, layout.barRadius);
    ctx.fillStyle = fill;
    ctx.fill();
  };
  const glow = (which: Parameters<typeof drawGlow>[1]) => {
    if (!plain) drawGlow(painter, which, bar.x, bar.y, bar.width);
  };
  /** The border flares up and settles. */
  const flare = ({ borders, glows }: Painter['flares']['normal'], sinceSec: number) => {
    const step = flareStep(flareShare(sinceSec));
    glow(glows[step]!);
    outline(borders[step]!, 2);
  };
  const dashed = (color: string) => {
    outline(UNDER_DASHES, 3);
    outline(color, 2, DASHES);
  };

  switch (note.type) {
    case 'Golden':
      ctx.globalAlpha = plain ? 1 : shimmer(sec);
      glow(painter.goldenGlow);
      shape(shades.goldenBar);
      outline(shades.goldenBorder, 2);
      ctx.globalAlpha = 1;
      if (sung.correctSinceSec !== null) flare(painter.flares.golden, sec - sung.correctSinceSec);
      break;
    case 'Rap': case 'RapGolden':
      shape(shades.rapBar);
      if (sung.hitAtSec !== null) flare(painter.flares.rap, sec - sung.hitAtSec);
      else dashed(shades.rapBorder);
      break;
    case 'Freestyle':
      shape(shades.freestyleBar);
      if (sung.segments.length) {
        glow(paint.freestyleGlow);
        outline(paint.freestyleBorder, 2);
      } else dashed(shades.freestyleBorder);
      break;
    case 'Normal':
      glow(paint.glow);
      shape(BAR_FILL[screen.settings.noteBarStyle]);
      outline(paint.border[screen.settings.noteBarStyle], 2);
      if (sung.correctSinceSec !== null) flare(painter.flares.normal, sec - sung.correctSinceSec);
  }
}

function drawSparkles(view: View, note: Note, sung: SungNote, bar: Rect): void {
  const { painter, sec, sungBeat } = view;
  for (const segment of sung.segments) {
    if (!segment.correct) continue;
    const end = segmentEnd(segment, sungBeat);
    const to = beatX(view, end);
    withStars(painter, painter.stars.golden, put =>
      goldenSparkles(bar, beatX(view, segment.from), to, sec, note.startBeat + segment.from, put));
    const beingHit = sungBeat < note.startBeat + note.lengthBeats && Math.abs(end - sungBeat) < 0.001;
    if (beingHit) withStars(painter, painter.stars.tip, put => put(to, bar.y + bar.height / 2, tipRadius(bar.height), tipAlpha(sec)));
  }
}

/** R for rap, ★ for golden rap, F for freestyle, above the bar's right end. */
function drawBadge(painter: Painter, note: Note, sung: SungNote, bar: Rect): void {
  const { ctx, theme } = painter;
  const mark = note.type === 'Rap' ? 'R' : note.type === 'RapGolden' ? '★' : note.type === 'Freestyle' ? 'F' : null;
  if (!mark) return;
  const height = BADGE_SIZE * LINE_HEIGHT + 2;
  const width = widthOf(painter, mark, BADGE_SIZE, 700) + 4;
  const x = bar.x + bar.width - 3 - width;
  const y = bar.y - 2 - height;
  ctx.fillStyle = SHADE;
  ctx.beginPath();
  ctx.roundRect(x, y, width, height, 2);
  ctx.fill();
  drawText(painter, mark, x + 2, y + 1, BADGE_SIZE, 700,
    note.type === 'Freestyle' ? theme.freestyle : sung.hitAtSec !== null ? theme.text : theme.rap);
}

/** On the row that was sung, above the bars. */
function drawWrong(view: View, note: Note): void {
  const { painter: { ctx }, layout, page, lane, paint, sungBeat } = view;
  for (const segment of lane.notes.get(note)?.segments ?? NOT_SUNG.segments) {
    if (segment.correct) continue;
    const x = beatX(view, segment.from);
    const row = pitchToRow(roundHalfEven(segment.rowPitch), page.average, page.rows);
    ctx.fillStyle = paint.wrong;
    ctx.beginPath();
    ctx.roundRect(x, rowTop(view, row), Math.max(2, beatX(view, segmentEnd(segment, sungBeat)) - x), layout.barHeight, layout.barRadius);
    ctx.fill();
  }
}

function drawRating(
  painter: Painter, screen: GameScreen, area: Rect, { rated }: SungLane, paint: PlayerPaint, sec: number, t: (key: string) => string,
): void {
  if (!rated) return;
  const since = sec - rated.atSec;
  if (rated.full && !screen.settings.reduceEffects) withStars(painter, paint.star, put => burst(area, since, put));
  const key = RATING_KEYS[rated.rating];
  const at = ratingAt(since);
  if (!key || !at) return;

  const { ctx, bar: { scale } } = painter;
  const image = wordImage(painter, t(key), ratingSize(area), ratingGlow(painter, paint, rated.rating));
  const way = area.height * 0.12;
  const [width, height] = [(image.width / scale) * at.scale, (image.height / scale) * at.scale];
  ctx.globalAlpha = at.alpha;
  ctx.drawImage(image, area.x + (area.width - width) / 2, area.y + (area.height - height) / 2 + way / 2 - way * at.rise, width, height);
  ctx.globalAlpha = 1;
}

/** Gold for perfect, the player's colour for awesome, white for great. */
const ratingGlow = ({ shades }: Painter, paint: PlayerPaint, rating: number): string =>
  rating === 8 ? shades.perfectGlow : rating === 7 ? paint.textGlow : shades.greatGlow;

const ratingSize = (area: Rect): number => Math.max(20, area.height * 0.11);

/** Makes the words for a player's lane now. */
export function makeRatings(painter: Painter, area: Rect, color: PlayerColor, t: (key: string) => string): void {
  for (const [rating, key] of Object.entries(RATING_KEYS)) {
    wordImage(painter, t(key), ratingSize(area), ratingGlow(painter, painter.players[color], Number(rating)));
  }
}
