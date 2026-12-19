/**
 * The one slider of the settings (docs/ui rule 5): − at its start and + at its end for single steps, drag the knob, or the keys. Nothing is
 * typed. A scale says where a value is on the track, what one step is, and how it is written.
 */
import { placeOf, stepped, valueAt } from '@uk/dj-panels/src/fader.ts';
import type { FaderRange } from '@uk/dj-panels/src/fader.ts';
import { knobOfMix, mixOfKnob, mixText } from '@uk/dj-panels/src/mix.ts';

export interface Scale {
  readonly min: number;
  readonly max: number;
  /** A double click on the knob goes back to it. */
  readonly reset: number;
  /** 0 to 1 along the track, and back. */
  place(value: number): number;
  at(place: number): number;
  /** So many single steps on; negative: back. Within `min` and `max`. */
  next(value: number, steps: number): number;
  /** "+6.0 dB", "55 %", "120 ms". */
  text(value: number): string;
}

/** Even steps, as most settings have. */
export function linear(range: FaderRange, text: (value: number) => string): Scale {
  return {
    min: range.min, max: range.max, reset: range.reset,
    place: value => placeOf(range, value),
    at: place => valueAt(range, place),
    next: (value, steps) => stepped(range, value + steps * range.step),
    text,
  };
}

/** Page Up and Page Down: so many steps. */
export const PAGE_STEPS = 10;

/** The value after this key; null: it is none of the slider's. As dj-panels' fader, and Page Up and Down for larger steps. */
export function valueAfterKey(scale: Scale, value: number, key: string): number | null {
  switch (key) {
    case 'ArrowLeft': case 'ArrowDown': return scale.next(value, -1);
    case 'ArrowRight': case 'ArrowUp': return scale.next(value, 1);
    case 'PageDown': return scale.next(value, -PAGE_STEPS);
    case 'PageUp': return scale.next(value, PAGE_STEPS);
    case 'Home': return scale.min;
    case 'End': return scale.max;
    default: return null;
  }
}

/** Whether − (−1) or + (1) still moves it. */
export const canStep = (scale: Scale, value: number, direction: -1 | 1): boolean => scale.next(value, direction) !== value;

/** The knob stays where the pointer took it. `at`: 0 to 1 along the track. */
export function dragFrom(scale: Scale, value: number, at: number): (at: number) => number {
  const offset = at - scale.place(value);
  return to => scale.at(Math.min(1, Math.max(0, to - offset)));
}

/** Where the value is written: beside the slider, or above it where room is tight (a table). */
export type ValuePlace = 'beside' | 'above';

// ──── The settings' scales ────

/** "+6.0 dB", "−42 dB", with a real minus. */
const signed = (value: number, digits: number): string => `${value > 0 ? '+' : value < 0 ? '−' : ''}${Math.abs(value).toFixed(digits)}`;

export const INPUT_GAIN = linear({ min: -40, max: 20, reset: -2, step: 0.5 }, db => `${signed(db, 1)} dB`);
export const GATE = linear({ min: -70, max: -20, reset: -50, step: 1 }, db => `${signed(db, 0)} dB`);
export const MIC_DELAY = linear({ min: 0, max: 500, reset: 0, step: 1 }, ms => `${Math.round(ms)} ms`);
/**
 * Even steps, but the track is not even: it bends at these points, [value, place]. So a wide range keeps room for the values used
 * most.
 */
export function bent(range: FaderRange, points: readonly (readonly [number, number])[], text: (value: number) => string): Scale {
  const along = (from: 0 | 1, to: 0 | 1, x: number): number => {
    const i = Math.max(1, points.findIndex(point => point[from] >= x));
    const [a, b] = [points[i - 1]!, points[Math.min(i, points.length - 1)]!];
    return a[from] === b[from] ? a[to] : a[to] + ((x - a[from]) / (b[from] - a[from])) * (b[to] - a[to]);
  };
  return {
    min: range.min, max: range.max, reset: range.reset,
    place: value => along(0, 1, Math.min(range.max, Math.max(range.min, value))),
    at: place => stepped(range, along(1, 0, Math.min(1, Math.max(0, place)))),
    next: (value, steps) => stepped(range, value + steps * range.step),
    text,
  };
}

/**
 * How late the TV plays: 0 to 800 ms, as today. The drawing's marks are evenly spaced, so the track bends to put each at its value:
 * a cable at ~15 ms a quarter in, TV and HDMI (50–150) in the middle, Bluetooth (150–300) three quarters in.
 */
export const LATENCY = bent({ min: 0, max: 800, reset: 0, step: 5 }, [[0, 0], [15, 0.25], [100, 0.5], [225, 0.75], [800, 1]], ms => `${Math.round(ms)} ms`);
/** A volume: 0 to 100 %, in whole per cent. */
export const VOLUME = linear({ min: 0, max: 1, reset: 0.8, step: 0.01 }, share => `${Math.round(share * 100)} %`);

/** What a volume makes of the sound: the players' volumes are cubic, so 50 % is −18 dB (dj-panels' `amplitudeOfVolume`). */
export const volumeDb = (share: number): string => (share <= 0 ? '−∞ dB' : `${signed(60 * Math.log10(share), 1)} dB`);

/** MIX steps by 1 % up to 100 %, then by half a dB up to +30 dB. The track is that of dj-panels' MIX knob: 100 % at 60 %. */
const PERCENT_NOTCHES = 100;
const DB_NOTCHES = 60;
const notchOf = (mix: number): number => (mix <= 1 ? Math.round(Math.max(0, mix) * 100) : PERCENT_NOTCHES + Math.round(40 * Math.log10(mix)));
const mixOfNotch = (notch: number): number => (notch <= PERCENT_NOTCHES ? notch / 100 : 10 ** ((notch - PERCENT_NOTCHES) / 40));

export const MIX: Scale = {
  min: 0, max: mixOfNotch(PERCENT_NOTCHES + DB_NOTCHES), reset: 0.8,
  place: knobOfMix,
  at: mixOfKnob,
  next: (mix, steps) => mixOfNotch(Math.min(PERCENT_NOTCHES + DB_NOTCHES, Math.max(0, notchOf(mix) + steps))),
  text: mixText,
};
