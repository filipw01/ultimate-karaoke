export type Difficulty = 'Easy' | 'Medium' | 'Hard';
export const DIFFICULTIES: readonly Difficulty[] = ['Easy', 'Medium', 'Hard'];

export interface PlayerView {
  readonly id: number;
  /** A phone holds this place: no device and no channel to choose, and never in the speakers. */
  readonly phone?: boolean;
  readonly name: string;
  /** blue, red, green or yellow: `--player-…` of the app's tokens. */
  readonly color: string;
  readonly active: boolean;
  /** How exactly their pitch must match: their own, or that of all. */
  readonly difficulty: Difficulty;
  readonly mic: Mic | null;
  /** Why it is not simply there, in the user's language: shared with other programs, in use by one, cannot be opened. null: nothing to say. */
  readonly micNote: string | null;
  /** What `micNote` says keeps it from being heard: a warning. Else it is only information. */
  readonly micBlocked: boolean;
  /** "No microphone" is not in it. A chosen one that is unplugged is. */
  readonly micOptions: readonly MicOption[];
  readonly inputGainDb: number;
  readonly gateDb: number;
  /** On the speakers: 1 is 100 %, above it is louder than the microphone gives, up to 31.6 (+30 dB). */
  readonly mixGain: number;
  readonly mixMuted: boolean;
  /** On the game's output. */
  readonly micDelayMs: number;
  /** Measured on this output, not estimated. */
  readonly calibrated: boolean;
  /** Their microphone is open. */
  readonly open: boolean;
}

export interface Mic {
  readonly deviceId: string;
  readonly side: 'Left' | 'Right' | 'Mono';
}

export interface MicOption {
  readonly mic: Mic;
  readonly label: string;
  /** The player who has it: it cannot be chosen. */
  readonly usedBy: string | null;
  /** As a player's `micNote`. It can still be chosen. */
  readonly note: string | null;
}

export interface CalibrationView {
  readonly playerId: number;
  readonly running: boolean;
  /** How it goes, how it ended, or why it failed. */
  readonly text: string;
  /** What was measured so far, one per tone that was heard. */
  readonly trialsMs: readonly number[];
  /** Of all, one after the other: which one it is. */
  readonly step?: { readonly at: number; readonly of: number } | null;
}

export interface OutputOption {
  readonly key: string;
  readonly label: string;
}

export interface ChosenOutput {
  /** Of one of the options, unless it is not there to choose now. */
  readonly key: string;
  readonly name: string;
  /** 0 to 1. */
  readonly gain: number;
  /** What is heard: `key`, the output that stands in for it, or "" while nothing can be heard. */
  readonly playingKey: string;
  /** While another output stands in for the chosen one, or none does: why, as a finished line. */
  readonly note: string | null;
}

/** An open microphone now. */
export interface Meter {
  readonly playerId: number;
  /** After the gain, before the gate: 0 to 1 (RMS). */
  readonly level: number;
  /** Below the gate: silence for the score and the speakers. */
  readonly gated: boolean;
  /** null: no note. */
  readonly midiNote: number | null;
  readonly frequencyHz: number | null;
  /** Scored, but almost silent in the room: which knob helps. `uk_core::players::QuietMicWatch`. */
  readonly quiet: QuietMicHint;
}

export type QuietMicHint = 'None' | 'RaiseMix' | 'RaiseGain';

/** Fast messages: drawn at once, never kept in a signal. Returns the function that ends it. */
export type Listen<T> = (listener: (message: T) => void) => () => void;

export const LYRICS_HIDING = ['None', 'LastWord', 'EveryThirdWord', 'EveryOtherWord', 'AllButFirstWord', 'All'] as const;
export type LyricsHiding = (typeof LYRICS_HIDING)[number];
