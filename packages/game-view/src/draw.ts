/** One frame of the game. */
import { drawScores } from './draw-result.ts';
import { stageLayer } from './core.ts';
import { drawLane, drawOpening, makeRatings } from './draw-lane.ts';
import type { Moment } from './draw-lane.ts';
import { drawStrip } from './draw-lyrics.ts';
import {
  codeBox, drawCountdown, drawCovering, drawPaused, drawBackdrop, drawSongbook, drawSpeedDrop, drawStart, drawSyncTest,
} from './draw-stages.ts';
import type { Area, Picture, Translate } from './draw-stages.ts';
import { drawGround, groundOf } from './ground.ts';
import { apartLayout, gameLayout, pairsLayout } from './layout.ts';
import type { GameLayout } from './layout.ts';
import { markFill } from './marks.ts';
import { SYLLABLE_SIZE, drawText, makeImages, useBars } from './painter.ts';
import type { Painter } from './painter.ts';
import { maskedSyllables } from './words.ts';
import { moveMeters } from './screen.ts';
import type { GameScreen, SongOnScreen } from './screen.ts';
import { aheadSec, beatAt } from './timing.ts';

/** What the app knows itself. */
export interface Surroundings {
  /** The canvas in CSS pixels, and device pixels per CSS pixel. */
  readonly width: number;
  readonly height: number;
  readonly scale: number;
  /** The text for a key of the language files, with its placeholders. */
  readonly t: Translate;
  readonly appName: string;
  readonly pictures: {
    readonly logo: Picture | null;
    /** The song's cover; the same blurred, from `blurPicture`; its background. `null`: none, or not loaded. */
    readonly cover: Picture | null;
    readonly blurred: Picture | null;
    readonly background: Picture | null;
  };
  /** A line through the lane at the song's beat. */
  readonly showPlayhead: boolean;
  /** `false`: the app shows its own pause screen, so the view draws no "PAUSED" over the game. Default `true`. */
  readonly showPaused?: boolean;
}

const PICTURE_ALPHA = 0.55;
/** A video that arrives late fades in for this long. */
const VIDEO_FADE_SEC = 0.5;
/** The screens without a lane are laid out for at least this size, and get smaller on a smaller one. */
const STAGE_WIDTH = 1280;
const STAGE_HEIGHT = 720;

function stageArea({ width, height, scale }: Pick<Surroundings, 'width' | 'height' | 'scale'>): Area {
  const fit = Math.min(width / STAGE_WIDTH, height / STAGE_HEIGHT);
  return { width: width / fit, height: height / fit, scale: scale * fit };
}

const showsCode = ({ stage: { state } }: GameScreen): boolean => state === 'Idle' || state === 'Loaded';

/** Whether a point of the canvas is on the songbook's code. A click there opens it over the whole window, which is the app's. */
export function isCodeAt(screen: GameScreen, width: number, height: number, x: number, y: number): boolean {
  if (screen.syncTest || !screen.display.songbook || !showsCode(screen)) return false;
  const area = stageArea({ width, height, scale: 1 });
  const box = codeBox(screen, area);
  const [boxX, boxY] = [x / area.scale - box.x, y / area.scale - box.y];
  return boxX >= 0 && boxX < box.width && boxY >= 0 && boxY < box.height;
}

/** Draws the game at a moment of the core's clock. */
export function drawScreen(painter: Painter, screen: GameScreen, around: Surroundings, nowCoreSec: number): void {
  const { ctx } = painter;
  const { state, countdown, speedDrop, hasVideo } = screen.stage;
  const { width, height, scale, pictures, t } = around;
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
  ctx.textBaseline = 'alphabetic';
  moveMeters(screen, nowCoreSec);

  const area = stageArea(around);
  const layer = stageLayer(state, hasVideo);
  if (layer === 'Video') {
    ctx.clearRect(0, 0, width, height);
    // Over the ground of a moment ago it fades in; after the countdown it is there at once.
    screen.videoSinceSec ??= screen.showsGround ? nowCoreSec : -Infinity;
    const ground = 1 - (nowCoreSec - screen.videoSinceSec) / VIDEO_FADE_SEC;
    screen.showsGround = ground > 0;
    if (ground > 0) drawGround(painter, screen, pictures, width, height, nowCoreSec, Math.min(1, ground));
  } else if (layer === 'Backdrop') {
    screen.videoSinceSec = null;
    screen.showsGround = true;
    drawGround(painter, screen, pictures, width, height, nowCoreSec, 1);
  } else {
    screen.videoSinceSec = null;
    screen.showsGround = false;
    drawBackdrop(ctx, around);
    const picture = layer === 'None' ? null : pictures.background ?? pictures.blurred ?? pictures.cover;
    if (picture) {
      drawCovering(ctx, picture, around, PICTURE_ALPHA);
      ctx.fillStyle = state === 'Score' ? '#09051f85' : '#09051f56';
      ctx.fillRect(0, 0, width, height);
    }
  }
  if (state === 'Playing' || state === 'Paused') drawGame(painter, screen, around, nowCoreSec);

  ctx.setTransform(area.scale, 0, 0, area.scale, 0, 0);
  if (screen.syncTest) return drawSyncTest(painter, screen, area, nowCoreSec, t);
  const free = screen.display.songbook ? { ...area, width: codeBox(screen, area).x } : area;
  switch (state) {
    case 'Idle': case 'Loaded': drawStart(painter, screen, free, around.appName, pictures.logo); break;
    case 'Countdown': if (countdown > 0) drawCountdown(painter, screen, area); break;
    case 'Paused': if (around.showPaused !== false) drawPaused(painter, area, t); break;
    case 'Score': drawScores(painter, screen, area, nowCoreSec, t); break;
    case 'Playing': if (speedDrop > 0) drawSpeedDrop(painter, speedDrop, area, t); break;
  }
  if (showsCode(screen)) drawSongbook(painter, screen, area, t);
}

function drawGame(painter: Painter, screen: GameScreen, around: Surroundings, nowCoreSec: number): void {
  const { song, tick } = screen;
  if (!song || !tick) return;
  const ahead = aheadSec(tick, nowCoreSec);
  const sec = tick.displaySec + ahead;
  const moment: Moment = { sec, beat: beatAt(sec, song.info.bpm, song.info.gapMs), speed: tick.speed };
  const layout = layoutOf(song, around.width, around.height);
  useBars(painter, layout.barHeight, layout.barRadius, around.scale);
  drawShade(painter, layout);
  for (let i = 0; i < song.lanes.length; i++) drawLane(painter, screen, layout, i, moment, around.showPlayhead, around.t);
  drawStrip(painter, screen, layout, moment, tick.clockSec + ahead, around.t);
}

const layoutOf = ({ lanes, voices, plan, apart }: SongOnScreen, width: number, height: number): GameLayout =>
  apart ? apartLayout(width, height, apart, !!plan) : plan ? pairsLayout(width, height, plan) : gameLayout(width, height, lanes.length, voices.length);

/** Darker at the bottom, for the time over any video. The lanes and the lyrics have a ground of their own. */
function drawShade({ ctx }: Painter, { width, height }: GameLayout): void {
  const shade = ctx.createLinearGradient(0, 0, 0, height);
  for (const [at, alpha] of [[0, 0.2], [0.3, 0], [0.8, 0], [1, 0.8]] as const) shade.addColorStop(at, `rgba(0, 0, 0, ${alpha})`);
  ctx.fillStyle = shade;
  ctx.fillRect(0, 0, width, height);
}

/**
 * Draws all of the song's text once, unseen, and makes every glow: the first use of a font or a picture takes long enough to
 * be seen as a stutter. Call it on "get ready". The screen itself is not touched. Without it the song only starts less
 * smoothly, so it never fails.
 */
export function warmUp(painter: Painter, screen: GameScreen, around: Surroundings): void {
  try {
    warm(painter, screen, around);
  } catch (error) {
    console.warn('The song starts without its text drawn ahead', error);
  }
}

function warm(painter: Painter, screen: GameScreen, around: Surroundings): void {
  const { song } = screen;
  if (!song) return;
  const { width, height, scale, t } = around;
  const layout = layoutOf(song, width, height);
  useBars(painter, layout.barHeight, layout.barRadius, scale);
  if (!screen.settings.reduceEffects) makeImages(painter);
  // On a canvas of its own, as large as the screen's so that it is drawn in the same way (small ones are not drawn by the
  // graphics card). It must never get a song's picture: these come from another address, and WebKit lets nobody read a
  // canvas that one was ever drawn on (SecurityError). The screen's canvas is such a one after its first cover.
  const canvas = painter.createCanvas();
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  const ctx = canvas.getContext('2d')!;
  const unseen: Painter = { ...painter, ctx };
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
  const color = painter.theme.text;
  for (const line of song.info.voices.flatMap(v => v.lines)) {
    const text = maskedSyllables(line, 'None').join('');
    drawText(unseen, text, width / 2, height / 2, layout.lineSize, 700, color, 'center');
    drawText(unseen, text, width / 2, height / 2, layout.nextSize, 600, color, 'center');
    if (song.lanes.length) drawText(unseen, text, width / 2, height / 2, SYLLABLE_SIZE, 600, color, 'center');
  }
  if (song.plan) song.lanes.forEach((lane, i) => drawOpening(unseen, layout.lanes[i]!, lane, 1));
  // Reading a pixel makes the browser draw now.
  ctx.getImageData(0, 0, 1, 1);
  // Its memory goes at once
  canvas.width = canvas.height = 0;
  song.lanes.forEach(({ info }, i) => {
    makeRatings(painter, layout.lanes[i]!, info.color, t);
    markFill(painter, info.color, info.mark);
  });
  groundOf(painter, screen, around.pictures);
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
