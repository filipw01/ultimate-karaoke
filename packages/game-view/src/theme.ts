/** Colours and the font. The microphones' colours are those of docs/ui. */
import type { PlayerColor } from './core.ts';

/** `#rrggbb`: the drawing mixes them and makes them see-through. */
type Hex = string;

export interface GameTheme {
  /** CSS font families. The font has to be loaded before anything is drawn or measured. */
  readonly fontFamily: string;
  readonly background: Hex;
  readonly text: Hex;
  readonly players: Readonly<Record<PlayerColor, Hex>>;
  /** What letters have instead, where a colour is too dark for them on a dark ground. */
  readonly names?: Readonly<Partial<Record<PlayerColor, Hex>>>;
  /** The lead-in bar, and the lyrics when nobody sings here. */
  readonly leadIn: Hex;
  /** Bars of golden notes, what is sung of them, rap and freestyle: hues no player has. */
  readonly golden: Hex;
  readonly goldenSung: Hex;
  readonly rap: Hex;
  readonly freestyle: Hex;
}

export const DEFAULT_THEME: GameTheme = {
  fontFamily: '"Inter Variable", Inter, "Noto Sans", system-ui, sans-serif',
  background: '#000000',
  text: '#ffffff',
  // The first four and pink as in docs/ui; violet, orange and white made to go with them.
  // Purple and teal (the fifth's and the seventh's) stay apart from the others also for the red-green blind.
  players: {
    blue: '#4da3ff', red: '#ff4d5e', green: '#3ddc97', yellow: '#ffd23f', violet: '#a37bff', orange: '#ff9a3c', white: '#f2f2f2', pink: '#ff5c8a',
    purple: '#8a4fd0', teal: '#1fa3a3',
  },
  names: { purple: '#c99cf2', teal: '#8ad8e6' },
  leadIn: '#4da3ff',
  golden: '#ffd23c',
  goldenSung: '#ffd700',
  rap: '#e040fb',
  freestyle: '#2dd4bf',
};

const channels = (color: Hex): [number, number, number] => {
  if (!/^#[0-9a-f]{6}$/i.test(color)) throw new Error(`Not a colour of the form #rrggbb: ${color}`);
  return [1, 3, 5].map(at => parseInt(color.slice(at, at + 2), 16)) as [number, number, number];
};

/** Light enough that white text on it would not show: the lyrics then sweep over a dimmer line. */
export function isLight(color: Hex): boolean {
  const [r, g, b] = channels(color);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 225;
}

export const withAlpha = (color: Hex, alpha: number): string => `rgba(${channels(color).join(', ')}, ${alpha})`;

/** `share` of a colour, the rest another with its own opacity (CSS `color-mix`). */
export function mix(color: Hex, share: number, other: Hex, otherAlpha: number): string {
  const b = channels(other);
  const rgb = channels(color).map((value, i) => Math.round(value * share + b[i]! * (1 - share)));
  return `rgba(${rgb.join(', ')}, ${Number((share + otherAlpha * (1 - share)).toFixed(3))})`;
}
