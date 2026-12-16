/** What was sung and the waveform, as plain numbers. The app gets them from the core or the engine. */

/**
 * The pitch at some moments, in song order: the pitch line, the vocal trace, what the microphone heard. Moments without a
 * voice are left out or NaN.
 */
export interface PitchTrack {
  readonly timesMs: ArrayLike<number>;
  /** MIDI numbers with their fraction, 60 = C4, in the octave that was sung. */
  readonly pitches: ArrayLike<number>;
  /** The usual time between two of them. */
  readonly stepMs: number;
}

/** The loudness of the vocals, 0 to 1. */
export interface Peaks {
  readonly values: ArrayLike<number>;
  /** 750 in today's editor. */
  readonly perSecond: number;
}

/** The first frame at or after a moment. */
export function firstFrom(timesMs: ArrayLike<number>, ms: number): number {
  let [low, high] = [0, timesMs.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (timesMs[middle]! < ms) low = middle + 1;
    else high = middle;
  }
  return low;
}

/** A sung pitch in the octave nearest to the note's: UltraStar counts no octaves. */
export const inOctaveOf = (pitch: number, target: number): number => pitch - 12 * Math.round((pitch - target) / 12);

/** The loudest between two moments, in between two peaks a value in between. */
export function peakBetween({ values, perSecond }: Peaks, fromSec: number, toSec: number): number {
  const last = values.length - 1;
  const first = Math.max(0, Math.floor(fromSec * perSecond));
  const end = Math.min(last, Math.floor(toSec * perSecond));
  if (end < 0 || first > last) return 0;
  if (first >= end) {
    const part = Math.max(0, Math.min(1, (fromSec + toSec) / 2 * perSecond - first));
    return values[first]! * (1 - part) + values[Math.min(first + 1, last)]! * part;
  }
  let loudest = 0;
  for (let i = first; i <= end; i++) loudest = Math.max(loudest, values[i]!);
  return loudest;
}
