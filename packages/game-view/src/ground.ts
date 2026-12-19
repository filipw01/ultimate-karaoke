/**
 * The ground while a song runs without a video (docs/ui rule 3): the cover's colours (else the background picture's),
 * much blurred, slowly drifting, under the shade of the between-songs page; without any picture the night of the start
 * screen. No square, no title.
 */
import type { Painter, Picture } from './painter.ts';
import type { GameScreen } from './screen.ts';

export interface GroundPictures { readonly cover: Picture | null; readonly background: Picture | null }

/** Made this small and large again: WebKit's canvas has no blur filter. */
const SMALLEST = 24;
const LARGEST = 384;
type Rgb = readonly [number, number, number];
/** The start screen's night (tv.css `--tv-night`) and its two glows, where they stand in shares of the screen. */
export const NIGHT: Rgb = [13, 11, 26];
const NIGHT_GLOWS = [[0.12, 0.08, '#4a1f8a'], [0.92, 0.95, '#0b5a7e']] as const;
/**
 * The night laid over a cover, as the between-songs page shades its picture (`#0d0b1ab3` at its lightest): white
 * words and the pale pills stay readable also on a white cover.
 */
export const COVER_SHADE = 0.7;
const SHADE = `rgba(${NIGHT.join(', ')}, ${COVER_SHADE})`;

/** What a cover of this average colour comes to under the shade; without a cover: the night. */
export function groundTone(cover: Rgb | null): Rgb {
  if (!cover) return NIGHT;
  return cover.map((c, i) => Math.round(c * (1 - COVER_SHADE) + NIGHT[i]! * COVER_SHADE)) as unknown as Rgb;
}

/** Softened once, then drawn many times. */
function soften(painter: Painter, { image, width, height }: Picture): Picture {
  const sizes: number[] = [];
  let size = Math.max(1, Math.min(512, Math.round(width)));
  for (; size > SMALLEST; size = Math.ceil(size / 2)) sizes.push(size);
  sizes.push(size);
  while (size < LARGEST) sizes.push(size *= 2);
  let source: CanvasImageSource = image;
  let canvas!: HTMLCanvasElement;
  for (const to of sizes) {
    canvas = painter.createCanvas();
    canvas.width = to;
    canvas.height = Math.max(1, Math.round((to * height) / Math.max(1, width)));
    const ctx = canvas.getContext('2d')!;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(source, 0, 0, canvas.width, canvas.height);
    source = canvas;
  }
  return { image: canvas, width: canvas.width, height: canvas.height };
}

/** The start screen's ground: its two glows on the night. */
function nightPicture(painter: Painter): Picture {
  const canvas = painter.createCanvas();
  const [width, height] = [160, 90];
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = `rgb(${NIGHT.join(', ')})`;
  ctx.fillRect(0, 0, width, height);
  for (const [x, y, color] of NIGHT_GLOWS) {
    const glow = ctx.createRadialGradient(x * width, y * height, 0, x * width, y * height, width * 0.7);
    glow.addColorStop(0, color);
    glow.addColorStop(1, `${color}00`);
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, width, height);
  }
  return { image: canvas, width, height };
}

/** The soft picture for this song. Made on its first use: call it on "get ready" too. */
export function groundOf(painter: Painter, _screen: GameScreen, { cover, background }: GroundPictures): Picture {
  const picture = cover ?? background;
  if (picture) {
    const made = painter.grounds.get(picture.image as object);
    if (made) return made;
    const soft = soften(painter, picture);
    painter.grounds.set(picture.image as object, soft);
    return soft;
  }
  let made = painter.colorGrounds.get('night');
  if (!made) {
    made = soften(painter, nightPicture(painter));
    painter.colorGrounds.set('night', made);
  }
  return made;
}

/** It drifts with the clock of the frame: this moves nothing of the song. */
export function drawGround(
  painter: Painter, screen: GameScreen, pictures: GroundPictures, width: number, height: number, nowSec: number, alpha: number,
): void {
  const { ctx } = painter;
  const { image, width: pictureWidth, height: pictureHeight } = groundOf(painter, screen, pictures);
  const turn = (periodSec: number) => Math.sin((2 * Math.PI * nowSec) / periodSec);
  // Larger than the screen by more than it drifts, so that no edge shows.
  const zoom = Math.max(width / pictureWidth, height / pictureHeight) * (1.3 + 0.05 * turn(61));
  const [drawnWidth, drawnHeight] = [pictureWidth * zoom, pictureHeight * zoom];
  ctx.globalAlpha = alpha;
  ctx.fillStyle = painter.theme.background;
  ctx.fillRect(0, 0, width, height);
  ctx.drawImage(image, (width - drawnWidth) / 2 + turn(47) * width * 0.06, (height - drawnHeight) / 2 + turn(53) * height * 0.06, drawnWidth, drawnHeight);
  if (pictures.cover ?? pictures.background) {
    ctx.fillStyle = SHADE;
    ctx.fillRect(0, 0, width, height);
  }
  ctx.globalAlpha = 1;
}
