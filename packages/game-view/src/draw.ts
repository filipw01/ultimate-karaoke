/** One frame of a display. */
import { stageLayer } from './core.ts';
import { drawLane, makeRatings } from './draw-lane.ts';
import type { Moment } from './draw-lane.ts';
import { drawStrip } from './draw-lyrics.ts';
import {
  codeBox, drawCountdown, drawCovering, drawGetReady, drawFullCode, drawPaused, drawScores, drawSongbook, drawSpeedDrop, drawStart, drawSyncTest,
} from './draw-stages.ts';
import type { Area, Picture, Translate } from './draw-stages.ts';
import { gameLayout } from './layout.ts';
import { SYLLABLE_SIZE, drawText, makeImages, useBars } from './painter.ts';
import type { Painter } from './painter.ts';
import { maskedSyllables } from './words.ts';
import { moveMeters } from './screen.ts';
import type { GameScreen } from './screen.ts';
import { aheadSec, beatAt } from './timing.ts';

/** What the app knows itself. */
export interface Surroundings {
  /** The canvas in CSS pixels, and device pixels per CSS pixel. */
  readonly width: number;
  readonly height: number;
  readonly scale: number;
  /** The text for a key of Ultrastar DJ's language files, with its placeholders. */
  readonly t: Translate;
  readonly appName: string;
  readonly pictures: {
    readonly logo: Picture | null;
    /** The song's cover; the same blurred, from `blurPicture`; its background. `null`: none, or not loaded. */
    readonly cover: Picture | null;
    readonly blurred: Picture | null;
    readonly background: Picture | null;
  };
  /** A line through the lane at the song's beat. Ultrastar DJ removed it. */
  readonly showPlayhead: boolean;
}

const PICTURE_ALPHA = 0.55;
/** The screens without a lane are laid out for at least this size, and get smaller on a smaller one. */
const STAGE_WIDTH = 1200;
const STAGE_HEIGHT = 720;

function stageArea({ width, height, scale }: Pick<Surroundings, 'width' | 'height' | 'scale'>): Area {
  const fit = Math.min(1, width / STAGE_WIDTH, height / STAGE_HEIGHT);
  return { width: width / fit, height: height / fit, scale: scale * fit };
}

const showsCode = ({ stage: { state } }: GameScreen): boolean => state === 'Idle' || state === 'Loaded' || state === 'Preview';

/**
 * What a click at a point of the canvas does to the songbook's code: open it on every display, or close it. The app tells
 * the core, and takes such a click away from the window: two quick ones are no double-click for fullscreen. Any key closes it
 * too, and does nothing else.
 */
export function codeClickAt(screen: GameScreen, width: number, height: number, x: number, y: number): 'open' | 'close' | null {
  const { songbook, codeFullScreen } = screen.display;
  if (!songbook) return null;
  if (codeFullScreen) return 'close';
  if (!showsCode(screen)) return null;
  const area = stageArea({ width, height, scale: 1 });
  const box = codeBox(screen, area);
  const [boxX, boxY] = [x / area.scale - box.x, y / area.scale - box.y];
  return boxX >= 0 && boxX < box.width && boxY >= 0 && boxY < box.height ? 'open' : null;
}

/** Draws the display at a moment of the core's clock. */
export function drawScreen(painter: Painter, screen: GameScreen, around: Surroundings, nowCoreSec: number): void {
  const { ctx } = painter;
  const { state, countdown, speedDrop, hasVideo } = screen.stage;
  const { width, height, scale, pictures, t } = around;
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
  ctx.textBaseline = 'alphabetic';
  moveMeters(screen, nowCoreSec);

  const area = stageArea(around);
  const { songbook, codeFullScreen } = screen.display;
  if (songbook && codeFullScreen) {
    ctx.setTransform(area.scale, 0, 0, area.scale, 0, 0);
    drawFullCode(painter, songbook, area, t);
    return;
  }

  const layer = stageLayer(state, hasVideo);
  if (layer === 'Video') ctx.clearRect(0, 0, width, height);
  else {
    ctx.fillStyle = painter.theme.background;
    ctx.fillRect(0, 0, width, height);
    const picture = layer === 'BlurredPicture' ? pictures.blurred : layer === 'Picture' ? pictures.cover
      : layer === 'Backdrop' ? pictures.background ?? pictures.cover : null;
    if (picture) drawCovering(ctx, picture, around, PICTURE_ALPHA);
  }
  if (state === 'Playing' || state === 'Paused') drawGame(painter, screen, around, nowCoreSec);

  ctx.setTransform(area.scale, 0, 0, area.scale, 0, 0);
  switch (state) {
    case 'Idle': case 'Loaded': drawStart(painter, screen, area, t, around.appName, pictures.logo); break;
    case 'Preview': drawGetReady(painter, screen, area, t); break;
    case 'Countdown': if (countdown > 0) drawCountdown(painter, countdown, area); break;
    case 'Paused': drawPaused(painter, area, t); break;
    case 'Score': drawScores(painter, screen, area, nowCoreSec, t); break;
    case 'Playing': if (speedDrop > 0) drawSpeedDrop(painter, speedDrop, area, t); break;
  }
  drawSyncTest(painter, screen, area, nowCoreSec, t);
  if (showsCode(screen)) drawSongbook(painter, screen, area, t);
}

function drawGame(painter: Painter, screen: GameScreen, around: Surroundings, nowCoreSec: number): void {
  const { song, tick } = screen;
  if (!song || !tick) return;
  const ahead = aheadSec(tick, nowCoreSec);
  const sec = tick.displaySec + ahead;
  const moment: Moment = { sec, beat: beatAt(sec, song.info.bpm, song.info.gapMs), speed: tick.speed };
  const layout = gameLayout(around.width, around.height, song.lanes.length);
  useBars(painter, layout.barHeight, layout.barRadius, around.scale);
  for (let i = 0; i < song.lanes.length; i++) drawLane(painter, screen, layout, i, moment, around.showPlayhead, around.t);
  drawStrip(painter, screen, layout, moment, tick.clockSec + ahead);
}

/**
 * Draws all of the song's text and every glow once, unseen: the first use of a font or a picture takes long enough to be
 * seen as a stutter. Call it on "get ready", then draw the screen again.
 */
export function warmUp(painter: Painter, screen: GameScreen, around: Surroundings): void {
  const { ctx } = painter;
  const { song } = screen;
  if (!song) return;
  const { width, height, scale, t } = around;
  const layout = gameLayout(width, height, song.lanes.length);
  useBars(painter, layout.barHeight, layout.barRadius, scale);
  if (!screen.settings.reduceEffects) makeImages(painter);
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
  const color = painter.theme.text;
  for (const line of song.info.voices.flatMap(v => v.lines)) {
    const text = maskedSyllables(line, 'None').join('');
    drawText(painter, text, width / 2, height / 2, layout.lineSize, 700, color, 'center');
    drawText(painter, text, width / 2, height / 2, layout.nextSize, 600, color, 'center');
    if (song.lanes.length) drawText(painter, text, width / 2, height / 2, SYLLABLE_SIZE, 600, color, 'center');
  }
  song.lanes.forEach(({ info }, i) => makeRatings(painter, layout.lanes[i]!, info.color, t));
  // Reading a pixel makes the browser draw now.
  ctx.getImageData(0, 0, 1, 1);
  ctx.clearRect(0, 0, width, height);
}

/** Wide enough for a soft picture on any screen. */
const BLURRED_WIDTH = 960;
const HALVINGS = 2;

/** The blurred cover for "get ready" and the scores. Made smaller and larger again: WebKit's canvas has no blur filter. */
export function blurPicture(painter: Painter, { image, width, height }: Picture): Picture {
  let source = image;
  let canvas!: HTMLCanvasElement;
  const widths = [0, ...Array.from({ length: HALVINGS }, (_, i) => i + 1), ...Array.from({ length: HALVINGS }, (_, i) => HALVINGS - 1 - i)]
    .map(halvings => BLURRED_WIDTH / 2 ** halvings);
  for (const to of widths) {
    canvas = painter.createCanvas();
    canvas.width = to;
    canvas.height = Math.max(1, Math.round((to * height) / width));
    const ctx = canvas.getContext('2d')!;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(source, 0, 0, canvas.width, canvas.height);
    source = canvas;
  }
  return { image: canvas, width: canvas.width, height: canvas.height };
}
