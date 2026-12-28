/** One lane: the singer's name, the microphone's badge and the points, the bars with what was sung, the wrong notes, the phrase's word. */
import { firstNoteBeat, isRap } from './core.ts';
import type { LyricLine, Note, NoteTrack, PlayerColor } from './core.ts';
import { burst, flareShare, goldenSparkles, noteStars, ratingAt, shimmer, tipAlpha, tipRadius } from './effects.ts';
import { PITCH_SETTLE_MS, LEAD_IN_SEC, activeLine, pitchToRow, roundHalfEven, shareAt } from './lane.ts';
import type { LanePage, NoteBox } from './lane.ts';
import { barTop } from './layout.ts';
import type { GameLayout, Rect } from './layout.ts';
import type { LaneInfo, SongMessage } from './messages.ts';
import { RING_HOLE, drawBadge, markFill, ringInset } from './marks.ts';
import { BASELINE, LINE_HEIGHT, SYLLABLE_SIZE, drawGlow, drawText, flareStep, fontOf, pageFor, widthOf, withStars, wordImage } from './painter.ts';
import type { Painter, PlayerPaint } from './painter.ts';
import type { GameScreen } from './screen.ts';
import { segmentEnd } from './sung.ts';
import type { SungLane, SungNote } from './sung.ts';
import { msToBeats, secondsAt } from './timing.ts';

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
  drawHead(painter, screen, layout, index, t);
  if (song.plan) {
    const beforeSec = firstWordSec(song.info, lane.track) - moment.sec - OPENING_ENDS_SEC;
    if (beforeSec > 0) return drawOpening(painter, area, lane, Math.min(1, beforeSec / OPENING_FADES_SEC));
  }
  if (line) drawPhrase(painter, screen, layout, index, moment, line, sungBeat, showPlayhead);
  // Also in an empty lane, after the last phrase or in a long pause: the word is not cut off.
  drawRating(painter, screen, area, lane, paint, moment.sec, t);
}

/** Until so long before a lane's first word it shows only whose it is. */
const OPENING_ENDS_SEC = 1.5;
const OPENING_FADES_SEC = 0.3;

const firstWordSec = ({ bpm, gapMs }: SongMessage, { lines }: NoteTrack): number =>
  lines[0] ? secondsAt(firstNoteBeat(lines[0]), bpm, gapMs) : -Infinity;

/** Of many singers everybody finds their lane: the name in it, large. */
export function drawOpening(painter: Painter, area: Rect, { info }: SungLane, alpha: number): void {
  const text = nameOf(info);
  const size = Math.min(area.height * 0.56, (area.width * 0.9 * 60) / Math.max(1, widthOf(painter, text, 60, 800)));
  painter.ctx.globalAlpha = alpha;
  drawText(painter, text, area.x + area.width / 2, area.y + area.height / 2 - size * 0.68, size, 800, painter.players[info.color].ink, 'center');
  painter.ctx.globalAlpha = 1;
}

const nameOf = (info: LaneInfo): string => (info.name || info.micName).toLocaleUpperCase();

function drawPhrase(
  painter: Painter, screen: GameScreen, layout: GameLayout, index: number, moment: Moment, line: LyricLine, sungBeat: number, showPlayhead: boolean,
): void {
  const { ctx } = painter;
  const song = screen.song!;
  const lane = song.lanes[index]!;
  const area = layout.lanes[index]!;
  const paint = painter.players[lane.info.color];
  const page = pageFor(painter, index, line, layout.rows, screen.hiding);
  if (!screen.settings.hideGridLines) {
    ctx.fillStyle = STAVE;
    for (let row = 0; row < layout.rows; row += 2) ctx.fillRect(area.x, Math.round(area.y + (row + 0.5) * layout.rowHeight), area.width, 1);
  }
  // In half lanes syllables here and there would be a riddle: all of a line, or none.
  const labels = song.plan ? page.boxes.every(box => !box.label || Math.max(3, area.width * box.width) > box.labelWidth + 6) : undefined;
  const view: View = { painter, layout, area, page, lane, paint, screen, sec: moment.sec, sungBeat, labels };
  for (const box of page.boxes) drawNote(view, box, song.info.hideNotes);
  for (const box of page.boxes) if (isPitched(box.note)) drawWrong(view, box.note);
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
  /** Whether the bars have their syllables; `undefined`: each one that has room. */
  readonly labels: boolean | undefined;
}

const NOT_SUNG: SungNote = { segments: [], perfect: false, correctSinceSec: null, hitAtSec: null };

/** Rap shows a hit by its border, since any voice is right. Freestyle has no score. */
const isPitched = (note: Note): boolean => note.type === 'Normal' || note.type === 'Golden';

const beatX = ({ area, page }: View, beat: number): number => area.x + area.width * shareAt(page, beat);
const rowTop = ({ area, layout }: View, row: number): number => barTop(area, layout, row);

/** "4 820": groups of three, apart by a narrow space, as in the drawing. */
export const pointsText = (points: number): string => `${Math.round(points)}`.replace(/\B(?=(\d{3})+$)/g, '\u202f');

/** Canvas maxWidth squeezes glyphs. Shorten labels at a character boundary instead. */
export function fit(painter: Painter, text: string, size: number, weight: 600 | 700 | 800, room: number): string {
  if (widthOf(painter, text, size, weight) <= room) return text;
  const chars = Array.from(text);
  let lo = 0, hi = chars.length;
  while (lo + 1 < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (widthOf(painter, chars.slice(0, mid).join('') + '…', size, weight) <= room) lo = mid;
    else hi = mid;
  }
  return chars.slice(0, lo).join('') + '…';
}

/** The lane's ground, the badge and the name at its top left, the points at its top right. */
function drawHead(painter: Painter, screen: GameScreen, layout: GameLayout, index: number, t: (key: string) => string): void {
  const { ctx, shades, theme } = painter;
  const song = screen.song!;
  const { info, score, silent } = song.lanes[index]!;
  const box = layout.boxes[index]!;
  const { unit, labelSize, badgeSize } = layout;
  ctx.fillStyle = !screen.stage.hasVideo ? shades.laneBox : song.plan ? shades.videoManyLanes : shades.videoLane;
  ctx.beginPath();
  ctx.roundRect(box.x, box.y, box.width, box.height, layout.boxRadius);
  ctx.fill();

  const top = box.y + 0.45 * unit;
  const meter = song.meters[index]!;
  const level = meter.reduce((sum, value) => sum + value, 0) / Math.max(1, meter.length);
  drawBadge(painter, box.x + 0.8 * unit + badgeSize / 2, top + (labelSize * LINE_HEIGHT) / 2, badgeSize, info.color, info.mark, level, info.phone);
  const name = nameOf(info);
  const x = box.x + 0.8 * unit + badgeSize * 1.5;
  const duet = song.info.voices.length > 1 && (info.voice === 0 || info.voice === 1);
  const scoreRoom = !duet || song.info.hidePoints ? 0 : widthOf(painter, pointsText(score), layout.pointsSize, 700) + unit;
  const room = box.x + box.width - 0.9 * unit - x - scoreRoom;
  const { ink } = painter.players[info.color];
  // A phone that sends nothing: said beside the name, and the name makes room for it, short of the points
  const notice = silent ? t('display.phone_silent') : '';
  const noticeSize = labelSize * 0.82;
  const noticeRoom = notice ? widthOf(painter, notice, noticeSize, 700) + 0.65 * unit : 0;
  const pointsRoom = song.info.hidePoints ? 0 : widthOf(painter, pointsText(Math.max(score, 88888)), layout.pointsSize, 700);
  const right = box.x + box.width - 1.9 * unit - pointsRoom;
  const sayAt = (at: number) => {
    if (notice) drawText(painter, fit(painter, notice, noticeSize, 700, right - at), at, top + (labelSize - noticeSize) * BASELINE, noticeSize, 700, MANY);
  };
  if (song.plan) {
    const sign = duet ? { texts: voiceSigns(info, t), away: song.plan.places[index]!.away } : null;
    const end = drawSinger(painter, layout, name, sign, ink, x, top, right - x - noticeRoom);
    sayAt(end + 0.65 * unit);
  } else {
    let singer = duet ? fit(painter, name, labelSize, 700, room * 0.5) : name;
    if (notice) singer = fit(painter, singer, labelSize, 700, right - x - noticeRoom);
    drawText(painter, singer, x, top, labelSize, 700, ink);
    let end = x + widthOf(painter, singer, labelSize, 700);
    if (duet) {
      const size = labelSize * 0.82;
      const at = end + 0.65 * unit;
      const voice = fit(painter, voiceName(info, t), size, 600, (notice ? right - noticeRoom : x + room) - at);
      drawText(painter, voice, at, top + (labelSize - size) * BASELINE, size, 600, theme.text);
      end = at + widthOf(painter, voice, size, 600);
    }
    sayAt(end + 0.65 * unit);
  }
  if (!song.info.hidePoints) {
    drawText(painter, pointsText(score), box.x + box.width - 0.9 * unit, box.y + 0.35 * unit, layout.pointsSize, 700, theme.text, 'right');
  }
}

const voiceName = (info: Pick<LaneInfo, 'voice' | 'voiceName'>, t: (key: string) => string): string =>
  info.voiceName?.trim() || t('book.voice').replace('{0}', String(info.voice + 1));

/**
 * The first voice of a duet is always the upper one, the second the lower one: at the names and at the words. The longest
 * first: with the part's name, with its first word, and alone.
 */
export function voiceSigns(info: Pick<LaneInfo, 'voice' | 'voiceName'>, t: (key: string) => string): readonly string[] {
  const sign = info.voice === 0 ? '▴' : '▾';
  const first = info.voiceName?.trim().split(/\s+/)[0];
  return [`${sign} ${voiceName(info, t)}`, ...(first ? [`${sign} ${first}`] : []), sign];
}

/** Many sing it: nobody's colour. For the words, and for the signs that lead to them. */
export const MANY = '#ffd9a0';
const ON_MANY = '#1a1224';

/** One of many: the name, and in a duet the sign of the voice, filled when its words are on the other side. Tells where it ended. */
function drawSinger(
  painter: Painter, { unit, labelSize }: GameLayout, name: string, sign: { texts: readonly string[]; away: boolean } | null, ink: string, x: number, top: number, room: number,
): number {
  const { ctx } = painter;
  if (!sign) {
    const singer = fit(painter, name, labelSize, 700, room);
    drawText(painter, singer, x, top, labelSize, 700, ink);
    return x + widthOf(painter, singer, labelSize, 700);
  }
  const size = labelSize * 0.82, inside = sign.away ? 0.4 * unit : 0, before = 0.75 * unit;
  // The singer's name comes first: the part's name is at its words too
  const free = room - before - 2 * inside;
  const singer = fit(painter, name, labelSize, 700, free - widthOf(painter, sign.texts.at(-1)!, size, 700));
  const singerWidth = widthOf(painter, singer, labelSize, 700);
  const text = sign.texts.find(one => widthOf(painter, one, size, 700) <= free - singerWidth) ?? sign.texts.at(-1)!;
  const at = x + singerWidth + before;
  drawText(painter, singer, x, top, labelSize, 700, ink);
  if (sign.away) {
    ctx.fillStyle = MANY;
    ctx.beginPath();
    ctx.roundRect(at, top + 0.03 * unit, widthOf(painter, text, size, 700) + 2 * inside, labelSize * 1.2, labelSize * 0.6);
    ctx.fill();
  }
  drawText(painter, text, at + inside, top + (labelSize - size) * BASELINE, size, 700, sign.away ? ON_MANY : MANY);
  return at + 2 * inside + widthOf(painter, text, size, 700);
}

function drawNote(view: View, box: NoteBox, hideNotes: boolean): void {
  const { painter, layout, area, lane, screen, sec, sungBeat } = view;
  const { ctx } = painter;
  const { note } = box;
  const plain = screen.settings.reduceEffects;
  const sung = lane.notes.get(note) ?? NOT_SUNG;
  const bar: Rect = { x: area.x + area.width * box.x, y: rowTop(view, box.row), width: Math.max(3, area.width * box.width), height: layout.barHeight };
  // Hidden notes: a bar only shows what was sung of it; rap and freestyle, which show a hit by their border, once hit.
  if (!hideNotes || (!isPitched(note) && (sung.hitAtSec !== null || sung.segments.length > 0))) drawBar(view, note, sung, bar);

  if (sung.segments.some(s => s.correct || note.type === 'Freestyle')) {
    const golden = note.type === 'Golden';
    const { color, mark } = lane.info;
    // The halo follows only the sung interval and extends outside the clip.
    if (!plain) for (const segment of sung.segments) {
      if (!segment.correct && note.type !== 'Freestyle') continue;
      const x = beatX(view, segment.from);
      drawGlow(painter, view.paint.glow, x, bar.y, Math.max(2, beatX(view, segmentEnd(segment, sungBeat)) - x));
    }
    ctx.save();
    ctx.beginPath();
    ctx.roundRect(bar.x, bar.y, bar.width, bar.height, layout.barRadius);
    ctx.clip();
    const fill = (style: string | CanvasPattern, inset: number) => {
      ctx.fillStyle = style;
      for (const segment of sung.segments) {
        if (!segment.correct && note.type !== 'Freestyle') continue;
        const x = beatX(view, segment.from);
        ctx.fillRect(x, bar.y + inset, Math.max(2, beatX(view, segmentEnd(segment, sungBeat)) - x), bar.height - 2 * inset);
      }
    };
    fill(markFill(painter, color, mark), 0);
    if (mark === 'ring') fill(RING_HOLE, ringInset(bar.height));
    ctx.restore();
    if (golden && !plain) drawSparkles(view, note, sung, bar);
  }
  if (hideNotes) return;

  if (box.label && (view.labels ?? bar.width > box.labelWidth + 6)) {
    const middle = bar.x + bar.width / 2;
    const top = bar.y + (bar.height - SYLLABLE_SIZE * LINE_HEIGHT) / 2;
    if (screen.song!.plan) {
      // The bars are low: a dark rim keeps the letters clear of colours, marks and the lines
      ctx.font = fontOf(painter, SYLLABLE_SIZE, 600);
      ctx.textAlign = 'center';
      ctx.lineJoin = 'round';
      ctx.lineWidth = 4.5;
      ctx.strokeStyle = 'rgba(9, 8, 24, 0.85)';
      ctx.strokeText(box.label, middle, top + SYLLABLE_SIZE * BASELINE);
    } else if (lane.info.mark !== 'plain' && sung.segments.some(segment => segment.correct || note.type === 'Freestyle')) {
      // Keep the white stripes and dots out of the letters, even halfway through a syllable.
      const height = SYLLABLE_SIZE * LINE_HEIGHT;
      ctx.fillStyle = 'rgba(9, 8, 24, 0.88)';
      ctx.beginPath();
      ctx.roundRect(middle - box.labelWidth / 2 - 3, top, box.labelWidth + 6, height, 4);
      ctx.fill();
    }
    drawText(painter, box.label, middle, top + 1, SYLLABLE_SIZE, 600, SHADE, 'center');
    drawText(painter, box.label, middle, top, SYLLABLE_SIZE, 600, painter.theme.text, 'center');
  }
  drawTypeBadge(painter, note, sung, bar);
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
  const flare = ({ borders, glows }: Painter['flares']['golden'], sinceSec: number) => {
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
      shape('#ffffff3a');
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
function drawTypeBadge(painter: Painter, note: Note, sung: SungNote, bar: Rect): void {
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
  const { painter, layout, page, lane, paint, sungBeat } = view;
  const { ctx } = painter;
  const { color, mark } = lane.info;
  for (const segment of lane.notes.get(note)?.segments ?? NOT_SUNG.segments) {
    if (segment.correct) continue;
    const x = beatX(view, segment.from);
    const row = pitchToRow(roundHalfEven(segment.rowPitch), page.average, page.rows);
    ctx.beginPath();
    ctx.roundRect(x, rowTop(view, row), Math.max(2, beatX(view, segmentEnd(segment, sungBeat)) - x), layout.barHeight, layout.barRadius);
    if (mark === 'ring') {
      ctx.strokeStyle = paint.wrong;
      ctx.lineWidth = Math.max(2, ringInset(layout.barHeight));
      ctx.stroke();
    } else if (mark === 'plain') {
      ctx.fillStyle = paint.wrong;
      ctx.fill();
    } else {
      ctx.fillStyle = markFill(painter, color, mark);
      ctx.globalAlpha = 0.5;
      ctx.fill();
      ctx.globalAlpha = 1;
    }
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
