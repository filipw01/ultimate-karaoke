/** The strip at the bottom: lyrics, elapsed and remaining, speed, progress. */
import { firstNoteBeat } from './core.ts';
import { LEAD_IN_SEC, activeLine } from './lane.ts';
import { ABOVE_PROGRESS, LINE_STEP, lineTop } from './layout.ts';
import type { GameLayout } from './layout.ts';
import { sweptTo, voicesAt } from './lyrics.ts';
import type { Voice } from './lyrics.ts';
import type { PlayerColor } from './core.ts';
import type { Moment } from './draw-lane.ts';
import { LINE_HEIGHT, drawText, lyricFor, perSize, widthOf } from './painter.ts';
import type { Painter } from './painter.ts';
import type { GameScreen } from './screen.ts';
import { clockText, elapsedSec, isSlowedOrFast, msToBeats, playedShare, remainingSec, secondsAt, speedText } from './timing.ts';

const BEHIND_LYRICS = 'rgba(0, 0, 0, 0.55)';
const SIDE = 24;

export function drawStrip(painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, clockSec: number): void {
  const { ctx, theme, shades } = painter;
  const { lyrics, progress } = layout;
  const song = screen.song!;
  ctx.fillStyle = BEHIND_LYRICS;
  ctx.fillRect(0, lyrics.y, layout.width, lyrics.height + progress.height);
  const color = screen.mode === 'NoLyrics' ? theme.leadIn : drawVoices(painter, screen, layout, moment);

  ctx.fillStyle = shades.track;
  ctx.fillRect(progress.x, progress.y, progress.width, progress.height);
  const { timeline } = song.info;
  if (!timeline) return;
  ctx.fillStyle = color;
  ctx.fillRect(progress.x, progress.y, progress.width * playedShare(timeline, clockSec), progress.height);

  const elapsed = drawPill(painter, layout, clockText(elapsedSec(timeline, clockSec)), SIDE);
  drawPill(painter, layout, clockText(remainingSec(timeline, clockSec)), layout.width - SIDE, true);
  if (isSlowedOrFast(moment.speed)) drawPill(painter, layout, speedText(moment.speed), SIDE + elapsed + layout.timeSize * 0.5);
}

/** `x`: its left edge, or its right one. Returns its width. */
function drawPill(painter: Painter, layout: GameLayout, text: string, x: number, fromRight = false): number {
  const { ctx, theme, shades } = painter;
  const size = layout.timeSize;
  const width = widthOf(painter, text, size, 600) + size * 1.2;
  const height = size * 1.6;
  const left = fromRight ? x - width : x;
  const top = layout.progress.y - ABOVE_PROGRESS - height;
  ctx.fillStyle = shades.pill;
  ctx.beginPath();
  ctx.roundRect(left, top, width, height, height / 2);
  ctx.fill();
  drawText(painter, text, left + width / 2, top + (height - size * LINE_HEIGHT) / 2, size, 600, theme.text, 'center');
  return width;
}

/** Returns the colour for the progress bar. */
function drawVoices(painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment): string {
  const { info, voices } = screen.song!;
  const shown = voicesAt(voices, moment.beat, msToBeats(info.bpm, LEAD_IN_SEC * 1000));
  const colorOf = (voice: Voice<PlayerColor>) => (voice.color ? painter.players[voice.color].color : painter.theme.leadIn);
  if (shown.length > 1) {
    // Two lines share the strip: smaller, without the next ones.
    const size = layout.lineSize * 0.75;
    const bottom = layout.progress.y - ABOVE_PROGRESS;
    shown.forEach((voice, i) =>
      drawLine(painter, screen, layout, moment, `voice ${i}`, voice, colorOf(voice), bottom - size * LINE_STEP * (2 - i), size, false));
  } else if (shown[0]) {
    drawLine(painter, screen, layout, moment, 'alone', shown[0], colorOf(shown[0]), lineTop(layout), layout.lineSize, true);
  }
  return shown[0] ? colorOf(shown[0]) : painter.theme.leadIn;
}

function drawLine(
  painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, place: string, voice: Voice<PlayerColor>, color: string,
  top: number, lineSize: number, withNext: boolean,
): void {
  const { ctx, theme, shades } = painter;
  const { info } = screen.song!;
  const line = activeLine(voice.track, moment.beat);
  if (!line) return;
  const lyric = lyricFor(painter, place, voice.track, line, screen.mode);
  const room = layout.width - 2 * SIDE;
  // A line too long for the screen gets smaller, around the same middle.
  const size = Math.min(lineSize, (lineSize * room) / Math.max(1, lyric.edges.at(-1)! * perSize(lineSize)));
  const lineY = top + ((lineSize - size) * LINE_HEIGHT) / 2;
  const width = lyric.edges.at(-1)! * perSize(size);
  const left = (layout.width - width) / 2;
  ctx.direction = lyric.rightToLeft ? 'rtl' : 'ltr';
  drawText(painter, lyric.text, left, lineY, size, 700, theme.text);
  const swept = sweptTo(lyric, moment.beat) * perSize(size);
  if (swept > 0) {
    // High and low enough for the marks of every script. Open where the line begins, for letters that lean out.
    const open = size / 2;
    ctx.save();
    ctx.beginPath();
    ctx.rect(lyric.rightToLeft ? left + width - swept : left - open, lineY - size / 2, swept + open, size * 2.2);
    ctx.clip();
    drawText(painter, lyric.text, left, lineY, size, 700, color);
    ctx.restore();
  }

  const untilSec = secondsAt(firstNoteBeat(line), info.bpm, info.gapMs) - moment.sec;
  if (untilSec > 0 && untilSec <= LEAD_IN_SEC) {
    const leadIn = layout.width * 0.3 * (untilSec / LEAD_IN_SEC);
    ctx.fillStyle = theme.leadIn;
    ctx.fillRect((layout.width - leadIn) / 2, top - 10, leadIn, 6);
  }
  if (withNext && lyric.next) {
    drawText(painter, lyric.next, layout.width / 2, top + layout.lineSize * LINE_STEP, layout.nextSize, 600, shades.nextLine, 'center', room);
  }
  ctx.direction = 'ltr';
}
