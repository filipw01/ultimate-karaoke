import type { EditorState } from '@uk/editor-model';
import { DEFAULT_THEME, arrange, createStage, createViewport, pointerDown, pointerMove, pointerUp } from '../src/index.ts';
import type { Effect, PitchTrack, Playback, Press, Scene, Stage, Viewport } from '../src/index.ts';
import { freeze } from '../../editor-model/test/helpers.ts';

export { freeze, open, select, selected, show, steps } from '../../editor-model/test/helpers.ts';

/** Beat 0 at x = 0, ten pixels a beat, 15 pixels a semitone with pitch 62 at y = 274, the notes 13 pixels high. The strip
 * ends at 74, the ruler starts at 474. */
export const stageOf = (editor: EditorState, view: Partial<Viewport> = {}): Stage =>
  freeze(createStage(editor, { ...createViewport(editor, 1000, 496, { zoom: 10 }), scrollX: 0, pitches: { min: 50, max: 74 }, ...view }));

/** The middle of a pitch's row there. */
export const yOf = (pitch: number): number => 274 + (62 - pitch) * 15;

/** Far from everything the tests press. */
export const paused: Playback = { playheadMs: 5800, playing: false, metronome: false };
export const playing: Playback = { ...paused, playing: true };

export const at = (x: number, y: number, keys: Partial<Press> = {}): Press =>
  ({ x, y, button: 0, shift: false, alt: false, mod: false, ...keys });

/** Presses, moves from point to point and lets go. */
export function drag(
  stage: Stage, points: readonly (readonly [x: number, y: number])[], keys: Partial<Press> = {}, playback = paused,
  trace: PitchTrack | null = null,
): { stage: Stage; effects: Effect[]; during: Stage } {
  const [[x, y] = [0, 0], ...rest] = points;
  let reaction = pointerDown(stage, playback, at(x, y, keys), trace);
  const effects = [...reaction.effects];
  for (const [toX, toY] of rest) {
    reaction = pointerMove(freeze(reaction.stage), at(toX, toY, keys));
    effects.push(...reaction.effects);
  }
  const during = freeze(reaction.stage);
  const [lastX, lastY] = points.at(-1)!;
  reaction = pointerUp(during, at(lastX, lastY, keys));
  effects.push(...reaction.effects);
  return { stage: freeze(reaction.stage), effects, during };
}

// ──── A canvas that remembers ────

/** One call that paints, with the colours and the opacity it was made with. */
export interface Painted {
  call: 'fillRect' | 'strokeRect' | 'fill' | 'stroke' | 'fillText';
  args: (number | string)[];
  color: string;
  alpha: number;
  width: number;
  dash: number[];
  /** The points of the path, for `fill` and `stroke`. */
  path: [number, number][];
}

/** Only what the drawing uses; anything else is an error. */
export class FakeContext {
  painted: Painted[] = [];
  fillStyle = '';
  strokeStyle = '';
  lineWidth = 1;
  globalAlpha = 1;
  font = '';
  textAlign = 'left';
  textBaseline = 'alphabetic';
  #dash: number[] = [];
  #path: [number, number][] = [];

  #paint(call: Painted['call'], args: Painted['args'], path: Painted['path'] = []) {
    const strokes = call.startsWith('stroke');
    const color = strokes ? this.strokeStyle : this.fillStyle;
    this.painted.push({ call, args, color, alpha: this.globalAlpha, width: this.lineWidth, dash: strokes ? this.#dash : [], path });
  }

  #point = (x: number, y: number) => void this.#path.push([x, y]);

  setLineDash(dash: number[]) { this.#dash = dash; }
  beginPath() { this.#path = []; this.#rounded = []; }
  closePath() {}
  moveTo = this.#point;
  lineTo = this.#point;
  arc = this.#point;
  rect = (x: number, y: number, width: number, height: number) => void this.#path.push([x, y], [x + width, y + height]);
  #rounded: number[] = [];
  roundRect = (x: number, y: number, w: number, h: number, radius: number) => {
    this.#rounded = [x, y, w, h, radius];
    this.rect(x, y, w, h);
  };
  fill() { this.#paint('fill', this.#rounded, this.#path); }
  stroke() { this.#paint('stroke', this.#rounded, this.#path); }
  clearRect() { this.painted = []; }
  fillRect(...args: number[]) { this.#paint('fillRect', args); }
  strokeRect(...args: number[]) { this.#paint('strokeRect', args); }
  fillText(...args: (number | string)[]) { this.#paint('fillText', args); }

  /** What was painted in this colour. */
  in = (color: string): Painted[] => this.painted.filter(p => p.color === color);
  texts = (): string[] => this.painted.filter(p => p.call === 'fillText').map(p => `${p.args[0]}`);
  get context() { return this as unknown as CanvasRenderingContext2D; }
}

export const sceneOf = (stage: Stage, rest: Partial<Scene> = {}): Scene =>
  ({ ...stage, ...paused, theme: DEFAULT_THEME, arranged: freeze(arrange(stage.editor)), ...rest });
