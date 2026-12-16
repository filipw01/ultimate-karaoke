/** Colours and the font. The default has Ultrastar DJ's values; the app makes its own from its design tokens. */
import type { PlayerColor } from './core.ts';

/** `#rrggbb`: the drawing mixes them and makes them see-through. */
type Hex = string;

export interface GameTheme {
  /** CSS font families. The font has to be loaded before anything is drawn or measured. */
  readonly fontFamily: string;
  readonly background: Hex;
  readonly text: Hex;
  readonly players: Readonly<Record<PlayerColor, Hex>>;
  /** The lead-in bar, and the lyrics when nobody sings here. */
  readonly leadIn: Hex;
  /** Bars of golden notes, what is sung of them, rap and freestyle: hues no player has. */
  readonly golden: Hex;
  readonly goldenSung: Hex;
  readonly rap: Hex;
  readonly freestyle: Hex;
  /** First, second and third place. */
  readonly trophies: readonly [gold: Hex, silver: Hex, bronze: Hex];
}

export const DEFAULT_THEME: GameTheme = {
  fontFamily: 'Inter, "Noto Sans", system-ui, sans-serif',
  background: '#000000',
  text: '#ffffff',
  players: { blue: '#4f8ef7', red: '#f75f5f', green: '#4ecb71', yellow: '#f7c84f' },
  leadIn: '#4f8ef7',
  golden: '#ffd23c',
  goldenSung: '#ffd700',
  rap: '#e040fb',
  freestyle: '#2dd4bf',
  trophies: ['#ffd700', '#c9d1d9', '#cd7f32'],
};

const channels = (color: Hex): [number, number, number] => {
  if (!/^#[0-9a-f]{6}$/i.test(color)) throw new Error(`Not a colour of the form #rrggbb: ${color}`);
  return [1, 3, 5].map(at => parseInt(color.slice(at, at + 2), 16)) as [number, number, number];
};

export const withAlpha = (color: Hex, alpha: number): string => `rgba(${channels(color).join(', ')}, ${alpha})`;

/** `share` of a colour, the rest another with its own opacity (CSS `color-mix`). */
export function mix(color: Hex, share: number, other: Hex, otherAlpha: number): string {
  const b = channels(other);
  const rgb = channels(color).map((value, i) => Math.round(value * share + b[i]! * (1 - share)));
  return `rgba(${rgb.join(', ')}, ${Number((share + otherAlpha * (1 - share)).toFixed(3))})`;
}
