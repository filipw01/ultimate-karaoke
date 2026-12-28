import { createPainter, createScreen, drawScreen, receive } from '../src/index.ts';
import type { GameMessage, GameScreen, LaneInfo, LyricLine, Note, NoteTrack, NoteType, Painter, PlaybackState, SongMessage, Surroundings, TickMessage } from '../src/index.ts';

export const note = (startBeat: number, lengthBeats: number, usPitch = 0, syllable = 'la ', type: NoteType = 'Normal'): Note =>
  ({ type, startBeat, lengthBeats, usPitch, syllable });
export const line = (...notes: Note[]): LyricLine => ({ startBeat: 0, notes });
export const track = (...lines: LyricLine[]): NoteTrack => ({ player: 0, lines });

/** One-note phrases of 4 beats, starting at these beats. */
export const phrasesAt = (...starts: number[]): NoteTrack => track(...starts.map(b => line(note(b, 4))));

export const laneOf = (playerId: number, voice = 0, micDelayMs = 0, rest: Partial<LaneInfo> = {}): LaneInfo => ({
  playerId, name: `Player ${playerId}`, micName: `Mic ${playerId}`, color: (['blue', 'red', 'green', 'yellow'] as const)[playerId - 1]!, mark: 'plain',
  voice, micDelayMs, ...rest,
});

/** A beat is 0.1 s, beat 0 is at 0 s. */
export const songOf = (voices: NoteTrack[], lanes: LaneInfo[] = [laneOf(1)], rest: Partial<SongMessage> = {}): SongMessage =>
  ({
    type: 'song', title: 'Nine Lives', artist: 'The Test Cats', bpm: 150, gapMs: 0, timeline: { startSec: 0, endSec: 100 }, voices, lanes,
    hideNotes: false, hidePoints: false, nextTitle: null, ...rest,
  });

export const tickAt = (sec: number, rest: Partial<TickMessage> = {}): TickMessage =>
  ({ type: 'tick', atCoreSec: sec, displaySec: sec, clockSec: sec, speed: 1, running: true, scores: [], levels: [], beats: [], ...rest });

export const stageOf = (state: PlaybackState, rest: { countdown?: number; speedDrop?: number; hasVideo?: boolean } = {}): GameMessage =>
  ({ type: 'stage', state, countdown: 0, speedDrop: 0, hasVideo: true, ...rest });

/** The view after these messages. */
export function screenAfter(...messages: GameMessage[]): GameScreen {
  const screen = createScreen();
  for (const message of messages) receive(screen, message);
  return screen;
}

/** Four numbers per beat for a tick: lane 0 sings these beats right. */
export const right = (from: number, to: number, lane = 0): number[] =>
  Array.from({ length: to - from }, (_, i) => [lane, from + i, 1, 0]).flat();

// ──── A canvas that remembers ────

export interface Painted {
  call: 'fillRect' | 'fill' | 'stroke' | 'fillText' | 'drawImage' | 'clearRect';
  args: unknown[];
  /** A CSS colour, or a `FakePattern` or `FakeGradient`. */
  color: string;
  alpha: number;
  width: number;
  dash: number[];
  /** Left, top, width and height of each rectangle in the path. */
  rects: number[][];
  /** The rectangle painting is limited to. */
  clip: number[] | null;
  font: string;
  /** Of a line: where it goes. */
  points: number[][];
  align: string;
}

/** What `createPattern` gives: the tile is a fake canvas, whose painting can be looked at. */
export interface FakePattern { readonly image: HTMLCanvasElement; setTransform(): void }
export const isPattern = (color: unknown): color is FakePattern => typeof color === 'object' && color !== null && 'image' in color;
/** What the gradient functions give: where, and its colours. */
export interface FakeGradient { readonly at: number[]; readonly stops: [number, string][]; addColorStop(at: number, color: string): void }
const gradient = (...at: number[]): FakeGradient => {
  const stops: [number, string][] = [];
  return { at, stops, addColorStop: (offset, color) => void stops.push([offset, color]) };
};
export const isGradient = (color: unknown): color is FakeGradient => typeof color === 'object' && color !== null && 'stops' in color;
/** The fake context of a fake canvas. */
export const contextOf = (canvas: HTMLCanvasElement): FakeContext => canvas.getContext('2d') as unknown as FakeContext;

const STATE = ['fillStyle', 'strokeStyle', 'lineWidth', 'globalAlpha', 'font', 'textAlign', 'direction', 'clipped', 'lineCap', 'lineJoin'] as const;

/** Only what the drawing uses; anything else is an error. */
export class FakeContext {
  painted: Painted[] = [];
  fillStyle = '';
  strokeStyle = '';
  lineWidth = 1;
  globalAlpha = 1;
  font = '';
  textAlign = 'left';
  textBaseline = '';
  direction = 'ltr';
  globalCompositeOperation = 'source-over';
  imageSmoothingQuality = 'low';
  shadowColor = 'transparent';
  shadowBlur = 0;
  shadowOffsetX = 0;
  shadowOffsetY = 0;
  clipped: number[] | null = null;
  /** For good, as WebKit has it: no `clearRect` takes it back. */
  hasPicture = false;
  #takes(image: unknown) {
    const canvas = image as Partial<HTMLCanvasElement>;
    this.hasPicture ||= !canvas.getContext || contextOf(canvas as HTMLCanvasElement).hasPicture;
  }
  #dash: number[] = [];
  #rects: number[][] = [];
  #points: number[][] = [];
  lineCap = 'butt';
  lineJoin = 'miter';
  #saved: Record<string, unknown>[] = [];

  #paint(call: Painted['call'], args: unknown[], rects: number[][] = []) {
    if (args.some(a => typeof a === 'number' && !Number.isFinite(a))) throw new Error(`${call} with ${args.join(', ')}`);
    const stroke = call === 'stroke';
    this.painted.push({
      call, args, rects, points: call === 'stroke' ? this.#points : [], color: stroke ? this.strokeStyle : this.fillStyle, alpha: this.globalAlpha, width: this.lineWidth,
      dash: stroke ? this.#dash : [], clip: this.clipped, font: this.font, align: this.textAlign,
    });
  }

  save() { this.#saved.push(Object.fromEntries(STATE.map(key => [key, this[key]]))); }
  restore() { Object.assign(this, this.#saved.pop()); }
  setTransform() {}
  translate() {}
  scale() {}
  setLineDash(dash: number[]) { this.#dash = dash; }
  beginPath() { this.#rects = []; this.#points = []; }
  closePath() {}
  moveTo(...point: number[]) { this.#points.push(point); }
  lineTo(...point: number[]) { this.#points.push(point); }
  bezierCurveTo() {}
  arc(x: number, y: number, r: number) { this.#rects.push([x - r, y - r, 2 * r, 2 * r]); }
  rect = (x: number, y: number, width: number, height: number) => void this.#rects.push([x, y, width, height]);
  roundRect = this.rect;
  clip() { this.clipped = this.#rects[0]!; }
  fill() { this.#paint('fill', [], this.#rects); }
  stroke() { this.#paint('stroke', [], this.#rects); }
  fillRect(...args: number[]) { this.#paint('fillRect', args); }
  clearRect(...args: number[]) { this.#paint('clearRect', args); }
  fillText(...args: unknown[]) { this.#paint('fillText', args); }
  drawImage(...args: unknown[]) { this.#takes(args[0]); this.#paint('drawImage', args); }
  /** As in WebKit: not once a picture of another address was drawn here, or a canvas that has one. */
  getImageData() { if (this.hasPicture) throw new DOMException('The operation is insecure.', 'SecurityError'); }
  createPattern(image: HTMLCanvasElement): FakePattern { this.#takes(image); return { image, setTransform() {} }; }
  createLinearGradient(...at: number[]) { return gradient(...at); }
  createRadialGradient(...at: number[]) { return gradient(...at); }
  /** Every letter is half as wide as its font is high. */
  strokeText() {}
  measureText(text: string) { return { width: [...text].length * 0.5 * Number(/(\d+(\.\d+)?)px/.exec(this.font)![1]) }; }

  in = (color: string): Painted[] => this.painted.filter(p => p.color === color);
  texts = (): string[] => this.painted.filter(p => p.call === 'fillText').map(p => `${p.args[0]}`);
  text = (text: string): Painted[] => this.painted.filter(p => p.call === 'fillText' && p.args[0] === text);
  images = (): Painted[] => this.painted.filter(p => p.call === 'drawImage');
}

export const fakeCanvas = (): HTMLCanvasElement => {
  const ctx = new FakeContext();
  return { width: 0, height: 0, getContext: () => ctx } as unknown as HTMLCanvasElement;
};

export const around: Surroundings = {
  width: 1920, height: 1080, scale: 1, t: key => `<${key}>`, appName: 'Karaoke', showPlayhead: false,
  pictures: { logo: null, cover: null, blurred: null, background: null },
};

/** Draws a frame and tells what was painted. */
export function frame(screen: GameScreen, nowCoreSec = 0, rest: Partial<Surroundings> = {}): FakeContext & { painter: Painter } {
  const ctx = new FakeContext();
  const painter = createPainter(ctx as unknown as CanvasRenderingContext2D, undefined, fakeCanvas);
  drawScreen(painter, screen, { ...around, ...rest }, nowCoreSec);
  return Object.assign(ctx, { painter });
}
