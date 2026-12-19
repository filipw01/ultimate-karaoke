/** Below the lanes: the lyrics, and the time as a thin line along the bottom edge with small type above it. */
import { firstNoteBeat } from './core.ts';
import { LEAD_IN_SEC, activeLine } from './lane.ts';
import { LINE_STEP, lineTop } from './layout.ts';
import type { GameLayout } from './layout.ts';
import { sweptTo, voicesAt } from './lyrics.ts';
import type { Voice } from './lyrics.ts';
import type { PlayerColor } from './core.ts';
import type { Moment } from './draw-lane.ts';
import { fillIn } from './draw-stages.ts';
import type { Translate } from './draw-stages.ts';
import { LINE_HEIGHT, drawText, lyricFor, perSize } from './painter.ts';
import type { Painter, PlayerPaint } from './painter.ts';
import type { GameScreen } from './screen.ts';
import { clockText, isSlowedOrFast, msToBeats, playedShare, remainingSec, secondsAt, speedText } from './timing.ts';

const SIDE = 24;
const APART = ' · ';

export function drawStrip(painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, clockSec: number, t: Translate): void {
  drawVoices(painter, screen, layout, moment);
  drawTime(painter, screen, layout, moment, clockSec, t);
}

/** The song and the speed at the left, the time left and the next song at the right. */
function drawTime(painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, clockSec: number, t: Translate): void {
  const { ctx, shades } = painter;
  const { progress, timeSize, timeTop, timeSide, width } = layout;
  const { title, artist, timeline, nextTitle } = screen.song!.info;
  ctx.fillStyle = shades.timeTrack;
  ctx.fillRect(progress.x, progress.y, progress.width, progress.height);
  const song = [title, artist, ...(isSlowedOrFast(moment.speed) ? [speedText(moment.speed)] : [])].filter(Boolean).join(APART);
  drawText(painter, song, timeSide, timeTop, timeSize, 600, shades.timeText, 'left', width / 2 - timeSide - timeSize);
  if (!timeline) return;
  ctx.fillStyle = shades.timePlayed;
  ctx.fillRect(progress.x, progress.y, progress.width * playedShare(timeline, clockSec), progress.height);
  const left = fillIn(t('display.time_left'), clockText(remainingSec(timeline, clockSec)));
  const then = nextTitle ? `${APART}${fillIn(t('display.then_song'), nextTitle)}` : '';
  drawText(painter, left + then, width - timeSide, timeTop, timeSize, 600, shades.timeText, 'right', width / 2 - timeSide - timeSize);
}

function drawVoices(painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment): void {
  const { info, voices } = screen.song!;
  const shown = voicesAt(voices, moment.beat, msToBeats(info.bpm, LEAD_IN_SEC * 1000));
  const paintOf = (voice: Voice<PlayerColor>): Pick<PlayerPaint, 'color' | 'light'> =>
    (voice.color ? painter.players[voice.color] : { color: painter.theme.leadIn, light: false });
  if (shown.length > 1) {
    // Two lines share the strip: smaller, without the next ones.
    const size = layout.lineSize * 0.75;
    const bottom = layout.lyrics.y + layout.lyrics.height;
    shown.forEach((voice, i) =>
      drawLine(painter, screen, layout, moment, `voice ${i}`, voice, paintOf(voice), bottom - size * LINE_STEP * (2 - i), size, false));
  } else if (shown[0]) {
    drawLine(painter, screen, layout, moment, 'alone', shown[0], paintOf(shown[0]), lineTop(layout), layout.lineSize, true);
  }
}

function drawLine(
  painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, place: string, voice: Voice<PlayerColor>,
  { color, light }: Pick<PlayerPaint, 'color' | 'light'>, top: number, lineSize: number, withNext: boolean,
): void {
  const { ctx, theme, shades } = painter;
  const { info } = screen.song!;
  const line = activeLine(voice.track, moment.beat);
  if (!line) return;
  const lyric = lyricFor(painter, place, voice.track, line, screen.hiding);
  const room = layout.width - 2 * SIDE;
  // A line too long for the screen gets smaller, around the same middle.
  const size = Math.min(lineSize, (lineSize * room) / Math.max(1, lyric.edges.at(-1)! * perSize(lineSize)));
  const lineY = top + ((lineSize - size) * LINE_HEIGHT) / 2;
  const width = lyric.edges.at(-1)! * perSize(size);
  const left = (layout.width - width) / 2;
  ctx.direction = lyric.rightToLeft ? 'rtl' : 'ltr';
  // On a light colour the sweep would not show over white.
  drawText(painter, lyric.text, left, lineY, size, 700, light ? shades.nextLine : theme.text);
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
