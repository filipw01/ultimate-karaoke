/** Between the lanes: the lyrics. Below all: the time as a thin line along the bottom edge with small type above it. */
import { firstNoteBeat } from './core.ts';
import { LEAD_IN_SEC, activeLine } from './lane.ts';
import { LINE_STEP, lineTop } from './layout.ts';
import type { GameLayout, Rect } from './layout.ts';
import { isTogether, sweptTo, voicesAt } from './lyrics.ts';
import type { Voice } from './lyrics.ts';
import type { PlayerColor } from './core.ts';
import { MANY, fit, voiceSigns } from './draw-lane.ts';
import type { Moment } from './draw-lane.ts';
import { fillIn } from './draw-stages.ts';
import type { Translate } from './draw-stages.ts';
import { LINE_HEIGHT, drawText, lyricFor, perSize, widthOf } from './painter.ts';
import type { Painter } from './painter.ts';
import type { GameScreen } from './screen.ts';
import { clockText, isSlowedOrFast, msToBeats, playedShare, remainingSec, secondsAt, speedText } from './timing.ts';

const APART = ' · ';

export function drawStrip(painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, clockSec: number, t: Translate): void {
  drawVoices(painter, screen, layout, moment, t);
  drawTime(painter, screen, layout, moment, clockSec, t);
}

/** The time left and the next song at the right; the speed at the left when it is not 1. Title and artist are on the
 * plan before and on the result after (docs/ui, rule 2). */
function drawTime(painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, clockSec: number, t: Translate): void {
  const { ctx, shades } = painter;
  const { progress, timeSize, timeTop, timeSide, width } = layout;
  const { timeline, nextTitle } = screen.song!.info;
  ctx.fillStyle = shades.timeTrack;
  ctx.fillRect(progress.x, progress.y, progress.width, progress.height);
  if (isSlowedOrFast(moment.speed)) drawText(painter, speedText(moment.speed), timeSide, timeTop, timeSize, 600, shades.timeText, 'left');
  if (!timeline) return;
  ctx.fillStyle = shades.timePlayed;
  ctx.fillRect(progress.x, progress.y, progress.width * playedShare(timeline, clockSec), progress.height);
  const left = fillIn(t('display.time_left'), clockText(remainingSec(timeline, clockSec)));
  const then = nextTitle ? `${APART}${fillIn(t('display.then_song'), nextTitle)}` : '';
  drawText(painter, left + then, width - timeSide, timeTop, timeSize, 600, shades.timeText, 'right', width / 2 - timeSide - timeSize);
}

/** Each voice has its own room, the first singers' nearer to the lanes above, so no words change their place. */
function drawVoices(painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, t: Translate): void {
  const { ctx, shades } = painter;
  const { info, voices } = screen.song!;
  const { lyrics, together } = layout;
  if (layout.panels) return drawPanels(painter, screen, layout, layout.panels, moment, t);
  ctx.fillStyle = screen.stage.hasVideo ? shades.videoLyrics : shades.laneBox;
  ctx.beginPath();
  ctx.roundRect(lyrics.x, lyrics.y, lyrics.width, lyrics.height, layout.boxRadius);
  ctx.fill();
  const shown = voicesAt(voices, moment.beat, msToBeats(info.bpm, LEAD_IN_SEC * 1000));
  const [first, second] = shown;
  if (first && second && isTogether(first.track, second.track, moment.beat)) {
    return drawLine(painter, screen, layout, moment, 'together', [first, second], together);
  }
  for (const voice of shown) {
    const at = voices.indexOf(voice);
    drawLine(painter, screen, layout, moment, `voice ${at}`, [voice], layout.voices[at] ?? together);
  }
}

/** A duet of many: each voice's words in a panel of their own beside its singers, and in one while both sing the same. */
function drawPanels(painter: Painter, screen: GameScreen, layout: GameLayout, panels: readonly Rect[], moment: Moment, t: Translate): void {
  const { ctx, shades } = painter;
  const { voices, lanes } = screen.song!;
  const { unit, together } = layout;
  // Clear of a line as wide as the panel, below it
  const size = layout.labelSize * 0.72;
  const signs = [0, 1].map(voice => voiceSigns(lanes.find(lane => lane.info.voice === voice)!.info, t)[0]!);
  const panel = (box: Rect, text: string) => {
    ctx.fillStyle = screen.stage.hasVideo ? shades.videoLyrics : shades.laneBox;
    ctx.beginPath();
    ctx.roundRect(box.x, box.y, box.width, box.height, layout.boxRadius);
    ctx.fill();
    // As far as the bar that counts down to the first word
    drawText(painter, fit(painter, text, size, 700, box.width * 0.3), box.x + 0.8 * unit, box.y + 0.15 * unit, size, 700, MANY);
  };
  if (isTogether(voices[0]!.track, voices[1]!.track, moment.beat)) {
    panel(layout.lyrics, signs.join('   '));
    return drawLine(painter, screen, layout, moment, 'together', voices, together);
  }
  panels.forEach((box, i) => {
    panel(box, signs[i]!);
    drawLine(painter, screen, layout, moment, `voice ${i}`, [voices[i]!], layout.voices[i]!);
  });
}

/** Of one voice, or of two that sing the same: then half of each letter has the colour of either. */
function sweepColor({ ctx, theme, players }: Painter, voices: readonly Voice<PlayerColor>[], top: number, size: number): string | CanvasGradient {
  const [first, second] = voices.map(({ color }) => (color ? players[color].ink : theme.leadIn));
  if (!second || first === second) return first!;
  const both = ctx.createLinearGradient(0, top + size * 0.3, 0, top + size * 1.1);
  for (const [at, color] of [[0, first!], [0.45, first!], [0.55, second], [1, second]] as const) both.addColorStop(at, color);
  return both;
}

function drawLine(
  painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, place: string, voices: readonly Voice<PlayerColor>[], area: Rect,
): void {
  const { ctx, theme, shades } = painter;
  const { info, plan } = screen.song!;
  const { track } = voices[0]!;
  const line = activeLine(track, moment.beat);
  if (!line) return;
  const { lineSize, nextSize } = layout;
  const top = lineTop(layout, area);
  const middle = area.x + area.width / 2;
  const lyric = lyricFor(painter, place, track, line, screen.hiding);
  // A line too long for the room gets smaller, around the same middle.
  const size = Math.min(lineSize, (lineSize * area.width) / Math.max(1, lyric.edges.at(-1)! * perSize(lineSize)));
  const lineY = top + ((lineSize - size) * LINE_HEIGHT) / 2;
  const width = lyric.edges.at(-1)! * perSize(size);
  const left = middle - width / 2;
  ctx.direction = lyric.rightToLeft ? 'rtl' : 'ltr';
  // On a light colour the sweep would not show over white.
  const light = !plan && voices.some(({ color }) => color && painter.players[color].light);
  drawText(painter, lyric.text, left, lineY, size, 700, light ? shades.nextLine : theme.text);
  const swept = sweptTo(lyric, moment.beat) * perSize(size);
  if (swept > 0) {
    // High and low enough for the marks of every script. Open where the line begins, for letters that lean out.
    const open = size / 2;
    ctx.save();
    ctx.beginPath();
    ctx.rect(lyric.rightToLeft ? left + width - swept : left - open, lineY - size / 2, swept + open, size * 2.2);
    ctx.clip();
    drawText(painter, lyric.text, left, lineY, size, 700, plan ? MANY : sweepColor(painter, voices, lineY, size));
    ctx.restore();
  }

  const untilSec = secondsAt(firstNoteBeat(line), info.bpm, info.gapMs) - moment.sec;
  if (untilSec > 0 && untilSec <= LEAD_IN_SEC) {
    const leadIn = layout.width * 0.3 * (untilSec / LEAD_IN_SEC);
    const height = layout.leadIn * 0.35;
    ctx.fillStyle = theme.leadIn;
    ctx.beginPath();
    ctx.roundRect(middle - leadIn / 2, area.y + layout.leadIn * 0.45, leadIn, height, height / 2);
    ctx.fill();
  }
  if (lyric.next) {
    const nextWidth = widthOf(painter, lyric.next, nextSize, 600);
    const small = Math.min(nextSize, (nextSize * area.width) / Math.max(1, nextWidth));
    const nextTop = top + lineSize * LINE_STEP + ((nextSize - small) * LINE_HEIGHT) / 2;
    drawText(painter, lyric.next, middle, nextTop, small, 600, shades.nextLine, 'center');
  }
  ctx.direction = 'ltr';
}
