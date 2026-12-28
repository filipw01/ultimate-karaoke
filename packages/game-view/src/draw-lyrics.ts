/** Between the lanes: the lyrics. Below all: the time as a thin line along the bottom edge with small type above it. */
import { endBeat, firstNoteBeat } from './core.ts';
import { LEAD_IN_SEC, activeLine } from './lane.ts';
import { LINE_STEP, lineTop } from './layout.ts';
import type { GameLayout, Rect } from './layout.ts';
import { goesOnAt, isOver, isTogether, sweptTo, voicesAt } from './lyrics.ts';
import type { Voice } from './lyrics.ts';
import type { PlayerColor } from './core.ts';
import { MANY, fit, voiceSigns } from './draw-lane.ts';
import { drawBadge } from './marks.ts';
import type { Moment } from './draw-lane.ts';
import { fillIn } from './draw-stages.ts';
import type { Translate } from './draw-stages.ts';
import { BASELINE, LINE_HEIGHT, drawText, lyricFor, perSize, widthOf } from './painter.ts';
import type { Painter } from './painter.ts';
import type { GameScreen } from './screen.ts';
import { beatAt, beatLengthSec, clockText, isSlowedOrFast, msToBeats, playedShare, remainingSec, secondsAt, speedText } from './timing.ts';

const APART = ' · ';
/** The label and the badges of a duet's words, in units, and their top in the box: small, to stay clear of the words. */
const VOICE_LABEL = 0.82;
const VOICE_LABEL_TOP = 0.1;
/** The words of a line that is waited for, until the bar counts down to them. */
const WAITING = 0.5;
/**
 * The count of a wait, above the line: its size in units, and what is free below it, down to the highest accent. It is on a
 * small ground of its own, which may stand a little over the words box, in the empty gap to the lanes.
 */
const COUNT = 0.9;
const COUNT_CLEAR = 0.14;
/** Inter from the baseline, in text sizes: a descender down, and the count's ground above and below. */
const DESCENT = 0.235;
const GROUND_UP = 0.9;
const GROUND_DOWN = 0.3;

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

/**
 * The words between the lanes. A duet has here each voice's own room only when nobody sings it here: with singers its
 * words are apart, see `drawApart`.
 */
function drawVoices(painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, t: Translate): void {
  const { ctx, shades } = painter;
  const { info, voices } = screen.song!;
  const { lyrics, together } = layout;
  if (layout.panels) return drawApart(painter, screen, layout, layout.panels, moment, t);
  ctx.fillStyle = screen.stage.hasVideo ? shades.videoLyrics : shades.laneBox;
  ctx.beginPath();
  ctx.roundRect(lyrics.x, lyrics.y, lyrics.width, lyrics.height, layout.boxRadius);
  ctx.fill();
  const shown = voicesAt(voices, moment.beat, msToBeats(info.bpm, LEAD_IN_SEC * 1000));
  const [first, second] = shown;
  if (first && second && isTogether(first.track, second.track, moment.beat)) {
    return drawLine(painter, screen, layout, moment, t, 'together', first, together);
  }
  for (const voice of shown) {
    const at = voices.indexOf(voice);
    drawLine(painter, screen, layout, moment, t, `voice ${at}`, voice, layout.voices[at] ?? together);
  }
}

/**
 * A duet with both voices sung: each voice's words at its own edge of the screen, where they stay, with its name and the
 * badge of everyone who sings it. The same words are at both.
 */
function drawApart(painter: Painter, screen: GameScreen, layout: GameLayout, panels: readonly Rect[], moment: Moment, t: Translate): void {
  const { ctx, shades } = painter;
  const { voices, lanes } = screen.song!;
  const { unit } = layout;
  const labelSize = VOICE_LABEL * unit;
  const tracks = voices.map(voice => voice.track);
  const together = !tracks.every(track => isOver(track, moment.beat)) && isTogether(tracks[0]!, tracks[1]!, moment.beat);
  panels.forEach((box, i) => {
    ctx.fillStyle = screen.stage.hasVideo ? shades.videoLyrics : shades.laneBox;
    ctx.beginPath();
    ctx.roundRect(box.x, box.y, box.width, box.height, layout.boxRadius);
    ctx.fill();

    const singers = lanes.filter(lane => lane.info.voice === i);
    const top = box.y + VOICE_LABEL_TOP * unit, step = labelSize * 1.45;
    let x = box.x + 0.8 * unit;
    // Short of the bar that counts down to the first word, in the middle
    const room = layout.width * 0.35 - x - singers.length * step - 0.6 * unit;
    const also = together ? APART + t('display.together') : '';
    const sign = fit(painter, voiceSigns(singers[0]!.info, t)[0]!, labelSize, 700, room - widthOf(painter, also, labelSize, 700)) + also;
    drawText(painter, sign, x, top, labelSize, 700, MANY);
    x += widthOf(painter, sign, labelSize, 700) + 0.6 * unit;
    for (const { info: { color, mark, phone } } of singers) {
      drawBadge(painter, x + labelSize / 2, top + (labelSize * LINE_HEIGHT) / 2, labelSize, color, mark, 0, phone);
      x += step;
    }

    const voice = voices[i]!;
    // In a voice of one the colour is theirs; several have one that is nobody's
    if (!isOver(voice.track, moment.beat)) drawLine(painter, screen, layout, moment, t, `voice ${i}`, voice, layout.voices[i]!, singers.length > 1);
  });
}

/** The width of a text with a number in it, with room for the longest it gets: what stands beside it never moves. */
function countWidth(painter: Painter, template: string, most: number, size: number, weight: 600 | 700): number {
  const digit = Math.max(...Array.from('0123456789', d => widthOf(painter, d, size, weight)));
  return widthOf(painter, template.replace('{0}', ''), size, weight) + `${Math.ceil(most)}`.length * digit;
}

/**
 * A voice's line with the next one below. A wait of `WAIT_SEC` or more is counted down: before the next line beside it, and
 * once nothing else is left to sing, above the line waited for, where its bar comes.
 */
function drawLine(
  painter: Painter, screen: GameScreen, layout: GameLayout, moment: Moment, t: Translate, place: string, { track, color }: Voice<PlayerColor>, area: Rect,
  isShared = !!screen.song!.plan,
): void {
  const { ctx, theme, shades } = painter;
  const { info } = screen.song!;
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
  const speed = moment.speed || 1;
  const startBeat = beatAt(info.timeline?.startSec ?? 0, info.bpm, info.gapMs);
  const beatSec = beatLengthSec(info.bpm) / speed;
  const at = track.lines.indexOf(line);
  const untilSec = secondsAt(firstNoteBeat(line), info.bpm, info.gapMs) - moment.sec;
  const wait = untilSec > LEAD_IN_SEC ? goesOnAt(track, at, startBeat, beatSec) : null;
  // On a light colour the sweep would not show over white.
  const light = !isShared && !!color && painter.players[color].light;
  if (wait) ctx.globalAlpha = WAITING;
  drawText(painter, lyric.text, left, lineY, size, 700, light ? shades.nextLine : theme.text);
  ctx.globalAlpha = 1;
  const swept = sweptTo(lyric, moment.beat) * perSize(size);
  if (swept > 0) {
    // High and low enough for the marks of every script. Open where the line begins, for letters that lean out.
    const open = size / 2;
    ctx.save();
    ctx.beginPath();
    ctx.rect(lyric.rightToLeft ? left + width - swept : left - open, lineY - size / 2, swept + open, size * 2.2);
    ctx.clip();
    drawText(painter, lyric.text, left, lineY, size, 700, isShared ? MANY : color ? painter.players[color].ink : theme.leadIn);
    ctx.restore();
  }

  if (untilSec > 0 && untilSec <= LEAD_IN_SEC) {
    const leadIn = layout.width * 0.3 * (untilSec / LEAD_IN_SEC);
    const height = layout.leadIn * 0.35;
    ctx.fillStyle = theme.leadIn;
    ctx.beginPath();
    ctx.roundRect(middle - leadIn / 2, area.y + layout.leadIn * 0.45, leadIn, height, height / 2);
    ctx.fill();
  }
  const coming = goesOnAt(track, at + 1, startBeat, beatSec);
  if (lyric.next) {
    const nextWidth = widthOf(painter, lyric.next, nextSize, 600);
    // Room beside the next line for its count, also while that is not shown: its words stay where they are
    const template = coming ? APART + t('display.in') : '';
    const most = coming ? (coming.beat - (at ? endBeat(track.lines[at - 1]!) : startBeat)) * beatSec : 0;
    const tail = coming ? countWidth(painter, template, most, nextSize, 600) : 0;
    const fits = !tail || nextWidth / 2 + tail <= area.width / 2;
    const small = Math.min(nextSize, (nextSize * area.width) / Math.max(1, nextWidth + (fits ? 0 : tail)));
    const nextTop = top + lineSize * LINE_STEP + ((nextSize - small) * LINE_HEIGHT) / 2;
    const scale = small / nextSize;
    // Too long with its count: both get smaller and share the middle
    const centre = fits ? middle : middle + (lyric.rightToLeft ? 1 : -1) * (tail * scale) / 2;
    // The line waited for stays the first to be read
    if (wait) ctx.globalAlpha = WAITING;
    drawText(painter, lyric.next, centre, nextTop, small, 600, shades.nextLine, 'center');
    ctx.globalAlpha = 1;
    if (coming && !wait) {
      const count = fillIn(template, Math.ceil((secondsAt(coming.beat, info.bpm, info.gapMs) - moment.sec) / speed));
      const beside = (nextWidth * scale) / 2;
      ctx.direction = 'ltr';
      drawText(painter, count, lyric.rightToLeft ? centre - beside - tail * scale : centre + beside, nextTop, small, 600, shades.timeText);
    }
  }
  if (wait) {
    // The words of the next line have their direction, this text has its own
    ctx.direction = 'ltr';
    const template = t(at ? 'display.goes_on' : 'display.starts_in');
    const countSize = COUNT * layout.unit;
    const baseline = top - COUNT_CLEAR * layout.unit - (1 - BASELINE) * lineSize - DESCENT * countSize;
    const countRoom = countWidth(painter, template, wait.sec, countSize, 700);
    ctx.fillStyle = screen.stage.hasVideo ? shades.videoLyrics : shades.laneBox;
    ctx.beginPath();
    ctx.roundRect(middle - countRoom / 2 - countSize / 2, baseline - GROUND_UP * countSize, countRoom + countSize, (GROUND_UP + GROUND_DOWN) * countSize, countSize / 2);
    ctx.fill();
    drawText(painter, fillIn(template, Math.ceil(untilSec / speed)), middle - countRoom / 2, baseline - BASELINE * countSize, countSize, 700, theme.leadIn);
  }
  ctx.direction = 'ltr';
}
