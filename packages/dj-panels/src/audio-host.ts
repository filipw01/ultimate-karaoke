/**
 * Microphones and outputs, as the core has them: `show.desk` in crates/uk-app. The types are those of `desk/view.rs`, so what comes out of
 * the app's bindings fits. The panels keep nothing: they show the view and send what the DJ does.
 *
 * - A command that fails rejects with a text for the DJ.
 * - A view with a lower `revision` than the last one is thrown away by the app before it gets here.
 */

export interface AudioView {
  readonly revision: number;
  readonly input: AudioInputView;
  readonly output: AudioOutputView;
  readonly djMic: DjMicView;
}

export interface AudioInputView {
  readonly players: readonly PlayerView[];
  /** What is wrong with the test; usually empty. */
  readonly status: string;
  readonly calibration: CalibrationView | null;
  /** The microphones are a song's: no test and no calibration now. */
  readonly inSong: boolean;
}

export type Difficulty = 'Easy' | 'Medium' | 'Hard';
export const DIFFICULTIES: readonly Difficulty[] = ['Easy', 'Medium', 'Hard'];

export interface PlayerView {
  readonly id: number;
  readonly name: string;
  /** blue, red, green or yellow: `--player-…` of the app's tokens. */
  readonly color: string;
  readonly active: boolean;
  /** How exactly their pitch must match: their own, or that of all. */
  readonly difficulty: Difficulty;
  readonly mic: Mic | null;
  /** Why it is not simply there, in the DJ's language: shared with other programs, in use by one, cannot be opened. null: nothing to say. */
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
}

export interface AudioOutputView {
  readonly options: readonly OutputOption[];
  readonly game: ChosenOutput;
  readonly preview: ChosenOutput;
  readonly gameName: string;
  readonly latencyMs: number;
  readonly syncTestRuns: boolean;
  /** Why the test cannot run now. */
  readonly syncTestBlocked: string | null;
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

export interface DjMicView {
  readonly mic: Mic | null;
  readonly micOptions: readonly MicOption[];
  readonly inputGainDb: number;
  readonly gateDb: number;
  /** As `mixGain` of a player. */
  readonly volume: number;
  readonly on: boolean;
  /** Opening it, which can take seconds. */
  readonly connecting: boolean;
  /** A microphone is chosen and no song runs. */
  readonly canTurnOn: boolean;
}

/** An open microphone now. */
export interface Meter {
  /** 0: the DJ's. */
  readonly playerId: number;
  /** After the gain, before the gate: 0 to 1 (RMS). */
  readonly level: number;
  /** Below the gate: silence for the score and the speakers. */
  readonly gated: boolean;
  /** null: no note. */
  readonly midiNote: number | null;
  readonly frequencyHz: number | null;
  /** Scored, but almost silent in the room: which knob helps. `uk_core::players::QuietMicWatch`; never for the DJ's. */
  readonly quiet: QuietMicHint;
}

export type QuietMicHint = 'None' | 'RaiseMix' | 'RaiseGain';

export const DJ = 0;

export type OutputChannel = 'Game' | 'Preview';

/** The commands of crates/uk-app/README.md ("Commands for the DJ's panels"), without the `set_dj_mic…` and the test tones of others. */
export interface AudioOutputHost {
  chooseOutput(channel: OutputChannel, key: string): Promise<void>;
  setLatency(ms: number): Promise<void>;
  startSyncTest(): Promise<void>;
  stopSyncTest(): Promise<void>;
  refreshDevices(): Promise<void>;
}

export interface AudioInputHost {
  setMic(playerId: number, mic: Mic | null): Promise<void>;
  setInputGain(playerId: number, db: number): Promise<void>;
  setGate(playerId: number, db: number): Promise<void>;
  setMixGain(playerId: number, gain: number): Promise<void>;
  /** Refused while a song runs. */
  setDifficulty(playerId: number, difficulty: Difficulty): Promise<void>;
  /** Exactly these are open then. */
  testMics(playerIds: readonly number[]): Promise<void>;
  /** The panel is closed: also the DJ's microphone, if the panel switched it on. */
  stopTests(): Promise<void>;
  refreshDevices(): Promise<void>;
  /** Takes about ten seconds; how it goes is in the view. */
  calibrate(playerId: number): Promise<void>;
  stopCalibration(): Promise<void>;
  setDjMic(mic: Mic | null): Promise<void>;
  setDjMicGain(db: number): Promise<void>;
  setDjMicGate(db: number): Promise<void>;
  setDjMicVolume(volume: number): Promise<void>;
  toggleDjMic(byTest: boolean): Promise<void>;
  onMeters: Listen<readonly Meter[]>;
}

/** Fast messages: drawn at once, never kept in a signal. Returns the function that ends it. */
export type Listen<T> = (listener: (message: T) => void) => () => void;
