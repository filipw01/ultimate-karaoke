/** Colours and fonts. The Workshop uses the dark palette unless light mode is selected. */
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
    /** GAP, START, END; a selected flag or line break; the time at the playhead. */
    readonly marker: string; readonly small: string; readonly time: string;
  };

  readonly rows: { readonly line: Color; readonly octave: Color; readonly label: Color };
  /** The lines of the beats, the strong ones brighter while the metronome is on. */
  readonly grid: {
    readonly measure: Color; readonly beat: Color; readonly half: Color; readonly single: Color;
    readonly measureClicked: Color; readonly beatClicked: Color;
  };
  readonly ruler: { readonly background: Color; readonly line: Color; readonly tick: Color; readonly label: Color; /** A syllable that is sung right now. */ readonly now: Color };

  readonly waveform: {
    readonly background: Color; readonly line: Color; readonly vocals: Color; readonly edited: Color; readonly music: Color; readonly opacity: number;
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
  /** `off`: the marked range while nothing is looped. */
  readonly loop: { readonly line: Color; readonly area: number; readonly off: Color; readonly offArea: number };
  /** `text`: its time while it is dragged; `hover`: the line under the mouse. */
  readonly playhead: { readonly line: Color; readonly text: Color; readonly hover: Color };
  /** The strip with the whole song: over what isn't on the screen, around what is; how strong the waveform is. */
  readonly strip: { readonly shade: Color; readonly frame: Color; readonly sound: number };
  readonly paste: Color;
  readonly box: { readonly line: Color; readonly area: number };

  /** Where what is dragged has snapped to, and where the blade cuts. */
  readonly snap: Color;
  readonly blade: Color;

  readonly pitchLine: Color;
  readonly recordedPitchLine: Color;
  readonly voice: SungColors;
  readonly mic: SungColors;
  /** Every pitch the microphone heard, as dots. */
  readonly micDots: Color;
}

export const DEFAULT_THEME: Theme = {
  background: '#0e0c1c', text: '#ffffff', textWordEnd: '#cccccc',
  fonts: {
    syllable: '700 11px system-ui', mark: 'bold 15px sans-serif', markSmall: 'bold 13px sans-serif',
    label: '10px monospace', marker: 'bold 11px monospace', small: '9px monospace', time: '600 12px ui-monospace, Menlo, Consolas, monospace',
  },
  rows: { line: '#211e34', octave: '#383452', label: '#918ba9' },
  grid: {
    measure: '#7070cc', beat: '#404078', half: '#30305a', single: '#252545', measureClicked: '#a0a0ff', beatClicked: '#8888ee',
  },
  ruler: { background: '#19162d', line: '#383452', tick: '#918ba9', label: '#d3cfe8', now: '#8fc5ff' },
  waveform: { background: '#151229', line: '#383452', vocals: '#a698ed', edited: '#68d4b0', music: '#5fae9b', opacity: 0.66 },
  cleanup: {
    muted: 'rgba(255, 107, 107, 0.4)', mutedSelected: 'rgba(255, 107, 107, 0.52)', mutedEdge: '#ff6b6b',
    recorded: 'rgba(100, 220, 100, 0.22)', recordedSelected: 'rgba(100, 220, 100, 0.38)', recordedEdge: '#80e080',
    armed: 'rgba(255, 200, 0, 0.28)', recording: 'rgba(255, 60, 60, 0.45)',
  },
  notes: {
    normal: { fill: null, border: null, mark: '' },
    golden: { fill: '#4da3ff', border: '#ffd23f', mark: '#ffd23f' },
    rap: { fill: '#4da3ff', border: '#4da3ff', mark: '#ff9800' },
    goldenRap: { fill: '#4da3ff', border: '#ffd23f', mark: '#ffd23f' },
    freestyle: { fill: '#b39ddb', border: '#ce93d8', mark: '#ce93d8' },
  },
  singers: { 1: '#4da3ff', 2: '#ff5c8a' },
  fill: { normal: 0.93, selected: 1, cut: 0.13, hollow: 0.07, hollowSelected: 0.2 },
  cutBorder: 0.4, otherSinger: 0.4,
  selection: '#ffffff', problem: '#ff1744', doubt: '#ffab40', found: '#ffcc00', foundCurrent: '#ff9500', joined: '#ef5350',
  lineBreak: '#ef5350', lineBreakSelected: '#ff3b30',
  gap: '#42e5ad', start: '#2dd4bf', startWrong: '#ff5252', end: '#ff6b35',
  downbeat: { line: '#7dd3fc', marker: '#6d5ff0', border: '#9b8ef8', active: '#a78bfa', activeBorder: '#c4b5fd' },
  flag: '#4ade80', flagSelected: '#22c55e',
  loop: { line: '#ffcb47', area: 0.08, off: '#b8b1d6', offArea: 0.06 },
  playhead: { line: '#ff5147', text: '#ffffff', hover: 'rgba(255, 255, 255, 0.4)' },
  strip: { shade: 'rgba(8, 6, 16, 0.5)', frame: '#e9e4ff', sound: 0.4 },
  paste: '#69f0ae', box: { line: '#42a5f5', area: 0.09 },
  snap: '#8fc5ff', blade: '#ff8a80',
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

export const LIGHT_THEME: Theme = {
  ...DEFAULT_THEME,
  background: '#faf9ff', text: '#18132d', textWordEnd: '#312b48',
  rows: { line: '#e7e4f2', octave: '#c4bfd9', label: '#544f69' },
  grid: { measure: '#928aad', beat: '#c2bbdb', half: '#dfdbef', single: '#ece8f8', measureClicked: '#5442ac', beatClicked: '#786ba6' },
  ruler: { background: '#ebe8f6', line: '#afa9c5', tick: '#756e90', label: '#302b48', now: '#2453c4' },
  waveform: { background: '#f0effb', line: '#d3cde5', vocals: '#6753b3', edited: '#15775e', music: '#2c8371', opacity: .73 },
  snap: '#1f5fc0', blade: '#c4281a',
  selection: '#261550', playhead: { line: '#d9261c', text: '#ffffff', hover: 'rgba(24, 19, 45, 0.4)' },
  strip: { shade: 'rgba(92, 82, 130, 0.22)', frame: '#3d3267', sound: 0.4 },
  gap: '#855300', start: '#066f5c', end: '#a32e14', doubt: '#995300', flag: '#086844',
  loop: { line: '#a86200', area: .09, off: '#756e90', offArea: .09 },
  notes: {
    ...DEFAULT_THEME.notes,
    golden: { fill: '#4da3ff', border: '#b46700', mark: '#885000' },
    goldenRap: { fill: '#4da3ff', border: '#b46700', mark: '#885000' },
    rap: { fill: '#4da3ff', border: '#2372bc', mark: '#8a4100' },
    freestyle: { fill: '#b39ddb', border: '#754ea1', mark: '#5d327c' },
  },
};
