/** How the user left a song: kept by the app, read again when the song is opened. */
import { SPEEDS } from './audio.ts';
import type { Source } from './audio.ts';
import { WAVEFORM, ZOOM } from '@uk/editor-view';
import type { FollowMode } from '@uk/editor-view';

export interface ViewSettings {
  readonly playheadMs: number | null;
  /** The beat in the middle of the view. null: the song is opened for the first time. */
  readonly middleBeat: number | null;
  readonly zoom: number;
  /** The waveform's height; 0: hidden. */
  readonly waveform: number;
  /** The music's track; false: folded. */
  readonly musicShown: boolean;
  readonly follow: FollowMode;
  /** null: the best one the song has. */
  readonly source: Source | null;
  readonly volume: number;
  readonly speed: number;
  readonly tones: boolean;
  readonly onlyActiveTones: boolean;
  readonly metronome: boolean;
}

export const FIRST_VIEW: ViewSettings = {
  playheadMs: null, middleBeat: null, zoom: ZOOM.start, waveform: WAVEFORM.start, musicShown: true, follow: 'page', source: null, volume: 0.8,
  speed: 1, tones: false, onlyActiveTones: false, metronome: false,
};

const isNumber = (min: number, max: number) => (value: unknown): value is number =>
  typeof value === 'number' && value >= min && value <= max;
const isOneOf = (...values: unknown[]) => (value: unknown): boolean => values.includes(value);

const FITS: { readonly [K in keyof ViewSettings]: (value: unknown) => boolean } = {
  playheadMs: isNumber(0, Infinity), middleBeat: isNumber(-Infinity, Infinity), zoom: isNumber(ZOOM.min, ZOOM.max),
  waveform: value => value === 0 || isNumber(WAVEFORM.min, WAVEFORM.max)(value), musicShown: isOneOf(true, false), follow: isOneOf('page', 'steady'),
  source: isOneOf('vocals', 'edited', 'original'), volume: isNumber(0, 1), speed: isOneOf(...SPEEDS),
  tones: isOneOf(true, false), onlyActiveTones: isOneOf(true, false), metronome: isOneOf(true, false),
};

/** Anything unreadable or unknown is as at the first time. */
export function readView(json: string | null): ViewSettings {
  let stored: unknown = null;
  try {
    stored = JSON.parse(json ?? 'null');
  } catch { /* not ours */ }
  const known = Object.entries(stored && typeof stored === 'object' ? stored : {})
    .filter(([key, value]) => Object.hasOwn(FITS, key) && FITS[key as keyof ViewSettings](value));
  return { ...FIRST_VIEW, ...Object.fromEntries(known) };
}

/** The source to play: the wanted one if the song has it. A song with edited vocals starts with them. */
export function chooseSource(wanted: Source | null, has: ReadonlySet<Source>): Source {
  if (wanted) return has.has(wanted) ? wanted : has.has('original') || !has.has('vocals') ? 'original' : has.has('edited') ? 'edited' : 'vocals';
  return has.has('edited') ? 'edited' : has.has('vocals') ? 'vocals' : 'original';
}
