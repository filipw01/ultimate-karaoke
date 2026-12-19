/**
 * The ground while a song runs without a video: the cover's colours (else the background picture's), much blurred,
 * slowly drifting; without any picture a quiet gradient from the singers' colours. No square, no title.
 */
import type { Painter, Picture } from './painter.ts';
import type { GameScreen } from './screen.ts';
import { withAlpha } from './theme.ts';

export interface GroundPictures { readonly cover: Picture | null; readonly background: Picture | null }

/** Made this small and large again: WebKit's canvas has no blur filter. */
const SMALLEST = 24;
const LARGEST = 384;
/** Over the colours, so that the lanes and the lyrics stay readable. */
const CALM = 'rgba(13, 11, 26, 0.3)';
/** Where the singers' colours glow in the gradient, in shares of its size. */
const SPOTS = [[0.25, 0.3], [0.8, 0.35], [0.55, 0.9], [0.15, 0.85]] as const;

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

/** The singers' colours on the dark of the drawing; the lead-in colour when nobody sings. */
function colorsPicture(painter: Painter, colors: readonly string[]): Picture {
  const canvas = painter.createCanvas();
  const [width, height] = [160, 90];
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#0d0b1a';
  ctx.fillRect(0, 0, width, height);
  colors.slice(0, SPOTS.length).forEach((color, i) => {
    const [x, y] = [SPOTS[i]![0] * width, SPOTS[i]![1] * height];
    const glow = ctx.createRadialGradient(x, y, 0, x, y, width * 0.6);
    glow.addColorStop(0, withAlpha(color, 0.5));
    glow.addColorStop(1, withAlpha(color, 0));
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, width, height);
  });
  return { image: canvas, width, height };
}

/** The soft picture for this song. Made on its first use: call it on "get ready" too. */
export function groundOf(painter: Painter, screen: GameScreen, { cover, background }: GroundPictures): Picture {
  const picture = cover ?? background;
  if (picture) {
    const made = painter.grounds.get(picture.image as object);
    if (made) return made;
    const soft = soften(painter, picture);
    painter.grounds.set(picture.image as object, soft);
    return soft;
  }
  const colors = [...new Set(screen.song?.lanes.map(lane => painter.players[lane.info.color].color) ?? [])];
  if (!colors.length) colors.push(painter.theme.leadIn);
  const key = colors.join();
  let made = painter.colorGrounds.get(key);
  if (!made) {
    made = soften(painter, colorsPicture(painter, colors));
    painter.colorGrounds.set(key, made);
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
  ctx.fillStyle = CALM;
  ctx.fillRect(0, 0, width, height);
  ctx.globalAlpha = 1;
}
