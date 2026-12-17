/** Colours and fonts. The default has today's values; the app makes its own from its design tokens. */
import { SINGER_COLORS } from '@uk/chart';
import type { Singer } from '@uk/chart';
import type { NoteType } from '@uk/editor-model';

/** Any CSS colour. */
type Color = string;

/** A hit on a normal note, on a golden one and on a rap one; `miss`: beside the note. */
export interface SungColors {
  readonly normal: Color;
  readonly golden: Color;
  readonly rap: Color;
  readonly miss: Color;
}

export interface Theme {
  readonly background: Color;
  readonly text: Color;
  /** Text that ends with a space. */
  readonly textWordEnd: Color;
  /** CSS fonts, with their sizes. */
  readonly fonts: {
    readonly syllable: string;
    /** ★, R and G above a note, and the smaller F. */
    readonly mark: string; readonly markSmall: string;
    /** The ruler and the pitches' names. */
    readonly label: string;
    /** GAP, START, END; a selected flag or line break; LOOP. */
    readonly marker: string; readonly small: string; readonly loop: string;
  };

  readonly rows: { readonly line: Color; readonly octave: Color; readonly label: Color };
  /** The lines of the beats, the strong ones brighter while the metronome is on. */
  readonly grid: {
    readonly measure: Color; readonly beat: Color; readonly half: Color; readonly single: Color;
    readonly measureClicked: Color; readonly beatClicked: Color;
  };
  readonly ruler: { readonly background: Color; readonly line: Color; readonly tick: Color; readonly label: Color };

  readonly waveform: {
    readonly background: Color; readonly line: Color; readonly vocals: Color; readonly edited: Color; readonly opacity: number;
  };
  /** A range of the vocals: muted, sung again, waiting to be recorded, being recorded. */
  readonly cleanup: {
    readonly muted: Color; readonly mutedSelected: Color; readonly mutedEdge: Color;
    readonly recorded: Color; readonly recordedSelected: Color; readonly recordedEdge: Color;
    readonly armed: Color; readonly recording: Color;
  };

  /** `null`: the singer's colour. */
  readonly notes: Readonly<Record<NoteType, { readonly fill: Color | null; readonly border: Color | null; readonly mark: Color }>>;
  /** A solo chart has the first one's. */
  readonly singers: Readonly<Record<Singer, Color>>;
  /** How strong a note is filled. `hollow`: what is sung shows through. */
  readonly fill: {
    readonly normal: number; readonly selected: number; readonly cut: number; readonly hollow: number; readonly hollowSelected: number;
  };
  readonly cutBorder: number;
  /** The other singer's notes. */
  readonly otherSinger: number;
  readonly selection: Color;
  readonly problem: Color;
  /** Where the engine wasn't sure. */
  readonly doubt: Color;
  readonly found: Color;
  readonly foundCurrent: Color;
  /** The dot of a syllable without a space. */
  readonly joined: Color;
  readonly lineBreak: Color;
  readonly lineBreakSelected: Color;

  readonly gap: Color;
  readonly start: Color;
  /** START after the first note. */
  readonly startWrong: Color;
  readonly end: Color;
  readonly downbeat: { readonly line: Color; readonly marker: Color; readonly border: Color; readonly active: Color; readonly activeBorder: Color };
  readonly flag: Color;
  readonly flagSelected: Color;
  readonly loop: { readonly line: Color; readonly area: number; readonly ruler: number };
  readonly playhead: { readonly playing: Color; readonly paused: Color };
  readonly paste: Color;
  readonly box: { readonly line: Color; readonly area: number };

  readonly pitchLine: Color;
  readonly recordedPitchLine: Color;
  readonly voice: SungColors;
  readonly mic: SungColors;
  /** Every pitch the microphone heard, as dots. */
  readonly micDots: Color;
}

export const DEFAULT_THEME: Theme = {
  background: '#0d1117', text: '#ffffff', textWordEnd: '#cccccc',
  fonts: {
    syllable: '10px sans-serif', mark: 'bold 15px sans-serif', markSmall: 'bold 13px sans-serif',
    label: '10px monospace', marker: 'bold 11px monospace', small: '9px monospace', loop: 'bold 9px monospace',
  },
  rows: { line: '#1a1a2e', octave: '#333333', label: '#555555' },
  grid: {
    measure: '#7070cc', beat: '#404078', half: '#30305a', single: '#252545', measureClicked: '#a0a0ff', beatClicked: '#8888ee',
  },
  ruler: { background: '#12121e', line: '#333333', tick: '#555555', label: '#888888' },
  waveform: { background: '#0a0a18', line: '#333333', vocals: '#4fc3f7', edited: '#68d4b0', opacity: 0.35 },
  cleanup: {
    muted: 'rgba(255, 107, 107, 0.4)', mutedSelected: 'rgba(255, 107, 107, 0.52)', mutedEdge: '#ff6b6b',
    recorded: 'rgba(100, 220, 100, 0.22)', recordedSelected: 'rgba(100, 220, 100, 0.38)', recordedEdge: '#80e080',
    armed: 'rgba(255, 200, 0, 0.28)', recording: 'rgba(255, 60, 60, 0.45)',
  },
  notes: {
    normal: { fill: null, border: null, mark: '' },
    golden: { fill: '#ffd700', border: '#4fc3f7', mark: '#ffd700' },
    rap: { fill: '#ff9800', border: '#4fc3f7', mark: '#ff9800' },
    goldenRap: { fill: '#ff9800', border: '#ffd700', mark: '#ffd700' },
    freestyle: { fill: '#b39ddb', border: '#ce93d8', mark: '#ce93d8' },
  },
  singers: SINGER_COLORS,
  fill: { normal: 0.27, selected: 0.53, cut: 0.13, hollow: 0.07, hollowSelected: 0.2 },
  cutBorder: 0.4, otherSinger: 0.4,
  selection: '#ffe082', problem: '#ff1744', doubt: '#ffab40', found: '#ffcc00', foundCurrent: '#ff9500', joined: '#ef5350',
  lineBreak: '#ef5350', lineBreakSelected: '#ff3b30',
  gap: '#ffd700', start: '#2dd4bf', startWrong: '#ff5252', end: '#ff6b35',
  downbeat: { line: '#7dd3fc', marker: '#6d5ff0', border: '#9b8ef8', active: '#a78bfa', activeBorder: '#c4b5fd' },
  flag: '#4ade80', flagSelected: '#22c55e',
  loop: { line: '#42a5f5', area: 0.13, ruler: 0.27 },
  playhead: { playing: '#ff5252', paused: '#ff8a80' },
  paste: '#69f0ae', box: { line: '#42a5f5', area: 0.09 },
  pitchLine: 'rgba(0, 220, 255, 0.55)', recordedPitchLine: 'rgba(80, 240, 120, 0.7)',
  voice: {
    normal: 'rgba(255, 80, 180, 0.45)', golden: 'rgba(255, 215, 0, 0.45)', rap: 'rgba(255, 152, 0, 0.45)',
    miss: 'rgba(255, 140, 50, 0.45)',
  },
  mic: {
    normal: 'rgba(102, 187, 106, 0.7)', golden: 'rgba(255, 215, 0, 0.65)', rap: 'rgba(255, 152, 0, 0.65)',
    miss: 'rgba(229, 57, 53, 0.55)',
  },
  micDots: 'rgba(255, 200, 50, 0.4)',
};
