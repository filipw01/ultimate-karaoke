/** What a fader does with the pointer and the keys. Only the knob moves it: a stray click on the track must not jump a level at a party. */

export interface FaderRange {
  readonly min: number;
  readonly max: number;
  /** A double click on the knob goes back to it. */
  readonly reset: number;
  /** The smallest step; what is told is a multiple of it. */
  readonly step: number;
}

const KEY_STEPS = 50;

const clamp = (value: number, min: number, max: number): number => Math.min(max, Math.max(min, value));

/** Not −0, and not 0.30000000000000004. */
export const stepped = ({ min, max, step }: FaderRange, value: number): number =>
  clamp(Number((Math.round(value / step) * step).toFixed(4)), min, max) + 0;

export const placeOf = ({ min, max }: FaderRange, value: number): number => (max <= min ? 0 : clamp((value - min) / (max - min), 0, 1));
export const valueAt = (range: FaderRange, place: number): number => stepped(range, range.min + clamp(place, 0, 1) * (range.max - range.min));

/** The value after this key; null: it is none of the fader's. */
export function valueAfterKey(range: FaderRange, value: number, key: string): number | null {
  const by = Math.max(range.step, (range.max - range.min) / KEY_STEPS);
  if (key === 'ArrowLeft' || key === 'ArrowDown') return stepped(range, value - by);
  if (key === 'ArrowRight' || key === 'ArrowUp') return stepped(range, value + by);
  if (key === 'Home') return range.min;
  if (key === 'End') return range.max;
  return null;
}

/** A knob under the pointer: it stays where it was taken. `place`, `at`: 0 to 1 along the track. */
export class Drag {
  readonly #range: FaderRange;
  readonly #offset: number;

  constructor(range: FaderRange, value: number, at: number) {
    this.#range = range;
    this.#offset = at - placeOf(range, value);
  }

  to(at: number): number {
    return valueAt(this.#range, at - this.#offset);
  }
}

/** How long a value is shown that the core has taken, until a view says it too. */
const PATIENCE_MS = 1000;

/**
 * A value on its way to the core. While it is dragged only the newest is sent, after the one before has arrived; until the core's view has
 * it, the fader shows what the user set and not what the view still says.
 */
export class Sending<T> {
  readonly #send: (value: T) => Promise<void>;
  readonly #changed: () => void;
  readonly #failed: (error: unknown) => void;
  readonly #later: (run: () => void, ms: number) => void;
  #set: { readonly value: T } | null = null;
  #next: { readonly value: T } | null = null;
  #isSending = false;
  #hasArrived = false;

  constructor(
    send: (value: T) => Promise<void>, changed: () => void, failed: (error: unknown) => void,
    later: (run: () => void, ms: number) => void = (run, ms) => void setTimeout(run, ms),
  ) {
    this.#send = send;
    this.#changed = changed;
    this.#failed = failed;
    this.#later = later;
  }

  /** What to show while the core says `known`. */
  shown(known: T): T {
    return this.#set ? this.#set.value : known;
  }

  set(value: T): void {
    this.#set = this.#next = { value };
    this.#hasArrived = false;
    this.#changed();
    if (!this.#isSending) void this.#go();
  }

  /** A new view of the core is there. */
  viewChanged(): void {
    if (this.#hasArrived) this.#forget();
  }

  async #go(): Promise<void> {
    this.#isSending = true;
    let last = this.#next;
    while (this.#next) {
      last = this.#next;
      this.#next = null;
      try {
        await this.#send(last.value);
      } catch (error) {
        this.#failed(error);
        if (!this.#next) this.#forget();
      }
    }
    this.#isSending = false;
    if (!this.#set || this.#set !== last) return;
    this.#hasArrived = true;
    this.#later(() => this.#set === last && this.#forget(), PATIENCE_MS);
  }

  #forget(): void {
    this.#set = null;
    this.#hasArrived = false;
    this.#changed();
  }
}
