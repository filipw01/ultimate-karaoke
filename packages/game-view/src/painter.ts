/**
 * The canvas with what is costly to make and drawn again in every frame: measured lines, colours, and small pictures of
 * glows and stars. A canvas blurs a shadow anew for every shape, so each glow is blurred once and then only copied.
 */
import { PLAYER_COLORS } from './core.ts';
import type { LyricLine, LyricsHiding, NoteTrack, PlayerColor } from './core.ts';
import { FLARES, flareAt } from './effects.ts';
import type { PutStar } from './effects.ts';
import { layOutPage } from './lane.ts';
import type { LanePage } from './lane.ts';
import { measureLine } from './lyrics.ts';
import type { LyricText } from './lyrics.ts';
import { DEFAULT_THEME, isLight, mix, withAlpha } from './theme.ts';
import type { GameTheme } from './theme.ts';

export type Context = CanvasRenderingContext2D;

/** A light around a bar. `image` fits `Painter.bar`; it is made when first needed. */
export interface Glow {
  readonly color: string;
  readonly alpha: number;
  readonly blur: number;
  image: GlowImage | null;
}

interface GlowImage { readonly canvas: HTMLCanvasElement; readonly margin: number; readonly cap: number }

/** A star with its halo, drawn large. */
export interface Star { readonly halo: string; readonly core: string; image: HTMLCanvasElement | null }

/** Steps of a flare: each is a picture of its own. 0.5 s in 15 steps, so each shows for two frames. */
const FLARE_STEPS = 15;

interface FlarePaint { readonly borders: readonly string[]; readonly glows: readonly Glow[] }

/** Everything drawn in one player's colour. */
export interface PlayerPaint {
  readonly color: string;
  /** Too light for white text on it. */
  readonly light: boolean;
  readonly sung: string;
  readonly wrong: string;
  readonly border: { readonly White: string; readonly Black: string };
  readonly glow: Glow;
  readonly freestyleBorder: string;
  readonly freestyleGlow: Glow;
  readonly textGlow: string;
  readonly star: Star;
  readonly showerStar: Star;
}

/** See-through versions of the theme's colours. */
const shadesOf = (theme: GameTheme) => ({
  goldenBar: withAlpha(theme.golden, 0.2), goldenBorder: withAlpha(theme.golden, 0.85), goldenSung: withAlpha(theme.goldenSung, 0.85),
  rapBar: withAlpha(theme.rap, 0.12), rapBorder: withAlpha(theme.rap, 0.85),
  freestyleBar: withAlpha(theme.freestyle, 0.12), freestyleBorder: withAlpha(theme.freestyle, 0.85),
  perfectGlow: withAlpha(theme.goldenSung, 0.3), greatGlow: withAlpha(theme.text, 0.2),
  nextLine: withAlpha(theme.text, 0.6), timeTrack: withAlpha(theme.text, 0.13), timePlayed: withAlpha(theme.text, 0.69),
  timeText: withAlpha(theme.text, 0.55), laneBox: 'rgba(0, 0, 0, 0.26)',
});

/** A picture that is loaded. */
export interface Picture { readonly image: CanvasImageSource; readonly width: number; readonly height: number }

interface BarShape { readonly height: number; readonly radius: number; readonly scale: number }

export interface Painter {
  readonly ctx: Context;
  readonly theme: GameTheme;
  readonly createCanvas: () => HTMLCanvasElement;
  readonly shades: ReturnType<typeof shadesOf>;
  readonly players: Readonly<Record<PlayerColor, PlayerPaint>>;
  readonly flares: { readonly normal: FlarePaint; readonly golden: FlarePaint; readonly rap: FlarePaint };
  readonly goldenGlow: Glow;
  readonly stars: { readonly white: Star; readonly golden: Star; readonly tip: Star };
  /** The size of the bars the glows were made for. */
  bar: BarShape;
  readonly glows: Glow[];
  /** The last phrase per lane, and the last lines per voice. */
  readonly pages: Map<number, LanePage>;
  readonly lyrics: Map<string, LyricText>;
  /** The words after a phrase, by text, size and glow. */
  readonly words: Map<string, HTMLCanvasElement>;
  /** The fills of the microphones' marks, by colour and mark, for the bars' size. */
  readonly marks: Map<string, CanvasPattern>;
  /** The soft grounds without a video: of a picture, or of the singers' colours. */
  readonly grounds: WeakMap<object, Picture>;
  readonly colorGrounds: Map<string, Picture>;
}

const STAR_WHITE = '#fffff2';

export function createPainter(
  ctx: Context, theme: GameTheme = DEFAULT_THEME, createCanvas = (): HTMLCanvasElement => document.createElement('canvas'),
): Painter {
  const glows: Glow[] = [];
  const glowOf = (color: string, alpha: number, blur: number): Glow => {
    const glow = { color, alpha, blur, image: null };
    glows.push(glow);
    return glow;
  };
  const starOf = (halo: string, core: string): Star => ({ halo, core, image: null });
  const flareOf = (curve: (typeof FLARES)[keyof typeof FLARES], color: string): FlarePaint => {
    const steps = Array.from({ length: FLARE_STEPS + 1 }, (_, i) => flareAt(curve, i / FLARE_STEPS));
    return { borders: steps.map(s => withAlpha(color, s.border)), glows: steps.map(s => glowOf(color, s.glow, s.blur)) };
  };
  const paintOf = (color: string): PlayerPaint => ({
    color, light: isLight(color), sung: withAlpha(color, 0.85), wrong: withAlpha(color, 0.5),
    border: { White: mix(color, 0.55, '#ffffff', 89 / 255), Black: mix(color, 0.55, '#ffffff', 140 / 255) },
    glow: glowOf(color, 0.3, 7), freestyleBorder: mix(color, 0.9, '#ffffff', 1), freestyleGlow: glowOf(color, 0.5, 16),
    textGlow: withAlpha(color, 0.35), star: starOf(withAlpha(color, 0.85), STAR_WHITE), showerStar: starOf(color, STAR_WHITE),
  });
  const { players } = theme;
  return {
    ctx, theme, createCanvas, glows, shades: shadesOf(theme),
    players: Object.fromEntries(PLAYER_COLORS.map(color => [color, paintOf(players[color])])) as Record<PlayerColor, PlayerPaint>,
    flares: {
      normal: flareOf(FLARES.normal, '#ffffff'), golden: flareOf(FLARES.golden, theme.goldenSung), rap: flareOf(FLARES.rap, theme.rap),
    },
    goldenGlow: glowOf(theme.golden, 0.45, 8),
    stars: {
      white: starOf(withAlpha(STAR_WHITE, 0.35), STAR_WHITE), golden: starOf('rgba(255, 180, 25, 0.55)', '#ffffa0'),
      tip: starOf(withAlpha(STAR_WHITE, 0.35), '#e6f0ff'),
    },
    bar: { height: 0, radius: 0, scale: 0 }, pages: new Map(), lyrics: new Map(), words: new Map(), marks: new Map(),
    grounds: new WeakMap(), colorGrounds: new Map(),
  };
}

export const flareStep = (share: number): number => Math.round(share * FLARE_STEPS);

// ──── Text ────

export type Weight = 600 | 700;
export const fontOf = (painter: Painter, size: number, weight: Weight): string => `${weight} ${size}px ${painter.theme.fontFamily}`;

/** Inter's measures, in text sizes: from the top of a line to its baseline, and to the next line. */
export const BASELINE = 0.969;
export const LINE_HEIGHT = 1.21;

export function widthOf(painter: Painter, text: string, size: number, weight: Weight): number {
  painter.ctx.font = fontOf(painter, size, weight);
  return painter.ctx.measureText(text).width;
}

/** `top`: of the line, not of the letters. */
export function drawText(
  painter: Painter, text: string, x: number, top: number, size: number, weight: Weight, color: string,
  align: 'left' | 'center' | 'right' = 'left', maxWidth?: number,
): void {
  const { ctx } = painter;
  ctx.font = fontOf(painter, size, weight);
  ctx.textAlign = align;
  ctx.fillStyle = color;
  if (maxWidth === undefined) ctx.fillText(text, x, top + size * BASELINE);
  else ctx.fillText(text, x, top + size * BASELINE, maxWidth);
}

const GLOW_OFFSETS = [[-3, 0], [3, 0], [0, -3], [0, 3], [-2, -2], [2, 2], [-2, 2], [2, -2]] as const;
const WORD_MARGIN = 4;

/** A word with a glow in one picture, so that both fade as one. It has `painter.bar.scale` pixels per CSS pixel. */
export function wordImage(painter: Painter, word: string, size: number, glow: string): HTMLCanvasElement {
  const { scale } = painter.bar;
  const key = [word, size, glow, scale].join('\n');
  const made = painter.words.get(key);
  if (made) return made;
  const canvas = painter.createCanvas();
  canvas.width = Math.ceil((widthOf(painter, word, size, 700) + 2 * WORD_MARGIN + size * 0.2) * scale);
  canvas.height = Math.ceil((size * LINE_HEIGHT + 2 * WORD_MARGIN) * scale);
  const ctx = canvas.getContext('2d')!;
  ctx.scale(scale, scale);
  ctx.font = fontOf(painter, size, 700);
  ctx.textAlign = 'center';
  const [x, y] = [canvas.width / scale / 2, WORD_MARGIN + size * BASELINE];
  ctx.fillStyle = glow;
  for (const [dx, dy] of GLOW_OFFSETS) ctx.fillText(word, x + dx, y + dy);
  ctx.fillStyle = painter.theme.text;
  ctx.fillText(word, x, y);
  painter.words.set(key, canvas);
  return canvas;
}

// ──── Phrases ────

export const SYLLABLE_SIZE = 16;

export function pageFor(painter: Painter, lane: number, line: LyricLine, rows: number, hiding: LyricsHiding): LanePage {
  const last = painter.pages.get(lane);
  if (last?.line === line && last.rows === rows && last.hiding === hiding) return last;
  const page = layOutPage(line, rows, hiding, text => widthOf(painter, text, SYLLABLE_SIZE, 600));
  painter.pages.set(lane, page);
  return page;
}

/** Measured at size 100: a width grows with the size. */
const MEASURED_SIZE = 100;
export const perSize = (size: number): number => size / MEASURED_SIZE;

export function lyricFor(painter: Painter, place: string, track: NoteTrack, line: LyricLine, hiding: LyricsHiding): LyricText {
  const last = painter.lyrics.get(place);
  if (last?.line === line && last.hiding === hiding) return last;
  const lyric = measureLine(track, line, hiding, text => widthOf(painter, text, MEASURED_SIZE, 700));
  painter.lyrics.set(place, lyric);
  return lyric;
}

// ──── Glows ────

/** Say this before drawing bars: glows are made for one size. */
export function useBars(painter: Painter, height: number, radius: number, scale: number): void {
  const { bar } = painter;
  if (bar.height === height && bar.radius === radius && bar.scale === scale) return;
  painter.bar = { height, radius, scale };
  for (const glow of painter.glows) glow.image = null;
  painter.words.clear();
  painter.marks.clear();
}

/** Ultrastar DJ draws two shadows, a tight bright one and a wide soft one. */
const HALOS = [{ blur: 0.7, alpha: 2.5 }, { blur: 2.2, alpha: 1.4 }];
/** Avalonia's blur as a canvas counts it (twice the deviation, which is 0.2887 × blur + 0.5). */
const shadowBlur = (blur: number): number => (blur > 0 ? 0.5774 * blur + 1 : 0);
const MIDDLE = 4;
/** Beyond the canvas, so that only the shadow of a shape is seen. */
const AWAY = 10_000;

function makeGlow(painter: Painter, glow: Glow): GlowImage {
  const { height, radius, scale } = painter.bar;
  const margin = Math.ceil(1.6 * shadowBlur(HALOS[1]!.blur * glow.blur));
  const cap = margin + Math.max(radius, margin);
  const canvas = painter.createCanvas();
  const width = 2 * cap + MIDDLE;
  canvas.width = Math.ceil(width * scale);
  canvas.height = Math.ceil((height + 2 * margin) * scale);
  const ctx = canvas.getContext('2d')!;
  ctx.scale(scale, scale);
  const bar = (dx: number) => {
    ctx.beginPath();
    ctx.roundRect(margin + dx, margin, width - 2 * margin, height, radius);
    ctx.fill();
  };
  ctx.shadowOffsetX = AWAY * scale;
  for (const halo of HALOS) {
    ctx.shadowBlur = shadowBlur(halo.blur * glow.blur) * scale;
    ctx.shadowColor = withAlpha(glow.color, Math.min(1, glow.alpha * halo.alpha));
    bar(-AWAY);
  }
  // Nothing inside: the bars are see-through.
  ctx.shadowColor = 'transparent';
  ctx.globalCompositeOperation = 'destination-out';
  bar(0);
  return { canvas, margin, cap };
}

/** Around a bar of the size told with `useBars`. The image is stretched in its middle only. */
export function drawGlow(painter: Painter, glow: Glow, x: number, y: number, width: number): void {
  if (glow.alpha <= 0 || glow.blur <= 0) return;
  const { ctx, bar: { scale } } = painter;
  const { canvas, margin, cap } = glow.image ??= makeGlow(painter, glow);
  const left = x - margin;
  const top = y - margin;
  const whole = width + 2 * margin;
  const side = Math.min(cap, whole / 2);
  const height = canvas.height / scale;
  const put = (from: number, fromWidth: number, to: number, toWidth: number) =>
    ctx.drawImage(canvas, from * scale, 0, fromWidth * scale, canvas.height, to, top, toWidth, height);
  put(0, side, left, side);
  if (whole > 2 * side) put(cap, MIDDLE, left + side, whole - 2 * side);
  put(2 * cap + MIDDLE - side, side, left + whole - side, side);
}

/** Makes all glows and stars now, not in the middle of a song. */
export function makeImages(painter: Painter): void {
  for (const glow of painter.glows) if (glow.alpha > 0 && glow.blur > 0) glow.image ??= makeGlow(painter, glow);
  const { stars, players } = painter;
  for (const star of [...Object.values(stars), ...Object.values(players).flatMap(p => [p.star, p.showerStar])]) star.image ??= makeStar(painter, star);
}

// ──── Stars ────

const HALO_SIZE = 1.9;
/** Radius of the picture, in its own pixels: no star is larger on a screen. */
const STAR_RADIUS = 32;

function makeStar(painter: Painter, star: Star): HTMLCanvasElement {
  const canvas = painter.createCanvas();
  const middle = Math.ceil(STAR_RADIUS * HALO_SIZE);
  canvas.width = canvas.height = 2 * middle;
  const ctx = canvas.getContext('2d')!;
  ctx.translate(middle, middle);
  // Four long points with a narrow waist.
  const waist = 0.22;
  for (const [radius, color] of [[STAR_RADIUS * HALO_SIZE, star.halo], [STAR_RADIUS, star.core]] as const) {
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.moveTo(0, -radius);
    for (const [x, y] of [[waist, -waist], [1, 0], [waist, waist], [0, 1], [-waist, waist], [-1, 0], [-waist, -waist]] as const) {
      ctx.lineTo(x * radius, y * radius);
    }
    ctx.closePath();
    ctx.fill();
  }
  return canvas;
}

/** Draws stars of one kind. The opacity is 1 again afterwards. */
export function withStars(painter: Painter, star: Star, draw: (put: PutStar) => void): void {
  const { ctx } = painter;
  const image = star.image ??= makeStar(painter, star);
  draw((x, y, radius, alpha) => {
    if (alpha <= 0.02) return;
    const half = (radius * image.width) / 2 / STAR_RADIUS;
    ctx.globalAlpha = alpha;
    ctx.drawImage(image, x - half, y - half, 2 * half, 2 * half);
  });
  ctx.globalAlpha = 1;
}
