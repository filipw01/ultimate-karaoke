/** Level meters: where a level is on the scale, and the line that holds the loudest moment. As `uk_core::playback::meter_scale` and Ultrastar
 * DJ's MeterFader. */

/** In dB. Yellow from `warnDb`, red from `clipDb`. */
export interface MeterScale {
  readonly minDb: number;
  readonly maxDb: number;
  readonly warnDb: number;
  readonly clipDb: number;
}

/** Every meter is yellow from 80 % and red from 90 % of its range, so they look alike. */
export const MUSIC: MeterScale = { minDb: -40, maxDb: 0, warnDb: -8, clipDb: -4 };
export const MICROPHONE: MeterScale = { minDb: -70, maxDb: 0, warnDb: -14, clipDb: -7 };

export const fractionOfDb = ({ minDb, maxDb }: MeterScale, db: number): number =>
  (maxDb <= minDb ? 0 : Math.min(1, Math.max(0, (db - minDb) / (maxDb - minDb))));

/** `amplitude`: 1 is full scale. */
export const fractionOf = (scale: MeterScale, amplitude: number): number => (amplitude > 0 ? fractionOfDb(scale, 20 * Math.log10(amplitude)) : 0);

/** What a volume setting makes of the music: the player's volume is cubic, 50 % is −18 dB. */
export const amplitudeOfVolume = (volume: number): number => (volume > 0 ? volume ** 3 : 0);

export const SEGMENTS = 30;

const HOLD_MS = 1000;
const FALL_PER_MS = 0.5 / 1000;
/** The line falls on smoothly after a frame that took long. */
const LONGEST_FRAME_MS = 100;

/** What one meter shows: `lit` segments, and the loudest moment, which stays for a second and then falls. */
export class MeterState {
  level = 0;
  peak = 0;
  #peakAtMs = 0;
  #lastFrameMs: number | null = null;
  readonly #scale: MeterScale;

  constructor(scale: MeterScale) {
    this.#scale = scale;
  }

  get lit(): number {
    return Math.round(this.level * SEGMENTS);
  }

  /** `amplitude`: of what is let through, 0 to 1. */
  hear(amplitude: number, nowMs: number): void {
    this.level = fractionOf(this.#scale, amplitude);
    if (this.level < this.peak) return;
    this.peak = this.level;
    this.#peakAtMs = nowMs;
  }

  /** A frame goes by. Returns whether another one is needed: none is at rest. */
  pass(nowMs: number): boolean {
    const passedMs = this.#lastFrameMs === null ? 0 : Math.min(nowMs - this.#lastFrameMs, LONGEST_FRAME_MS);
    this.#lastFrameMs = nowMs;
    if (nowMs - this.#peakAtMs > HOLD_MS) this.peak = Math.max(this.level, this.peak - FALL_PER_MS * passedMs);
    const goesOn = this.peak > this.level + 0.001;
    if (!goesOn) this.#lastFrameMs = null;
    return goesOn;
  }
}

/** One frame callback for all that moves, and none while nothing does. */
export class Frames {
  readonly #moving = new Set<(nowMs: number) => boolean>();
  readonly #request: (frame: (nowMs: number) => void) => void;
  #isWaiting = false;

  constructor(request: (frame: (nowMs: number) => void) => void) {
    this.#request = request;
  }

  /** `draw` is called with every frame until it returns false. */
  start(draw: (nowMs: number) => boolean): void {
    this.#moving.add(draw);
    if (this.#isWaiting) return;
    this.#isWaiting = true;
    this.#request(nowMs => this.#frame(nowMs));
  }

  stop(draw: (nowMs: number) => boolean): void {
    this.#moving.delete(draw);
  }

  #frame(nowMs: number): void {
    this.#isWaiting = false;
    for (const draw of this.#moving) if (!draw(nowMs)) this.#moving.delete(draw);
    const [next] = this.#moving;
    if (next) this.start(next);
  }
}
