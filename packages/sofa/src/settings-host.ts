/**
 * What the settings window shows and asks for. Close to dj-panels' `AudioInputHost` and `AudioOutputHost`, which the app has today:
 * the same commands where they exist, and a few new ones that the drawing (docs/ui/tv-settings.html) has. The README says which are new.
 *
 * - The window keeps nothing: it shows the views and calls the host.
 * - A command that fails rejects with a text for the user.
 * - A view with a lower `revision` than the last one is thrown away by the app before it gets here.
 */
import type { CalibrationView, ChosenOutput, Difficulty, Listen, Meter, Mic, OutputOption, PlayerView } from '@uk/dj-panels/src/audio-host.ts';

/** As `uk_core::players::MicColor` and `MicMark`, and @uk/game-view. */
export const MIC_COLORS = ['blue', 'red', 'yellow', 'green', 'violet', 'orange', 'white', 'pink'] as const;
export type MicColor = (typeof MIC_COLORS)[number];
export const MIC_MARKS = ['plain', 'striped', 'dotted', 'ring'] as const;
export type MicMark = (typeof MIC_MARKS)[number];

export const PAGES = [
  'microphones', 'sound', 'game', 'video', 'songs', 'online', 'phones', 'making', 'language', 'shortcuts', 'log',
] as const;
export type SettingsPage = (typeof PAGES)[number];

// ──── Microphones ────

/** A microphone: a player slot of today with its name, colour and mark (D22). */
export interface MicView extends Omit<PlayerView, 'color' | 'name'> {
  /** "Microphone 2" when it has none. */
  readonly micName: string;
  readonly color: MicColor;
  readonly mark: MicMark;
  /** Its device is there. */
  readonly connected: boolean;
  /** The chosen device's name, as in its list. */
  readonly deviceLabel: string;
  /** Not used tonight; set up as before tomorrow. */
  readonly offTonight: boolean;
}

/** An input device: its name, and whether it has a left and a right channel. */
export interface MicDevice {
  readonly deviceId: string;
  readonly label: string;
  readonly stereo: boolean;
}

export type StartWhen = 'AllHeard' | 'StartPressed';
export type MicGone = 'GoOn' | 'Pause';

export interface MicrophonesView {
  readonly revision: number;
  readonly mics: readonly MicView[];
  /** All input devices there are now, and the chosen ones that are not. */
  readonly devices: readonly MicDevice[];
  /** The output the delays are for: "HDMI 4 (TV)". */
  readonly outputName: string;
  /** What is wrong with a test; usually empty. */
  readonly status: string;
  readonly calibration: CalibrationView | null;
  /** Heard in the speakers now (`setHeard`). */
  readonly heardId: number | null;
  /** A song runs: no test and no calibration now. */
  readonly inSong: boolean;
  /** Of all microphones; null while they differ. */
  readonly difficulty: Difficulty | null;
  /** All microphones together in the speakers (as `volumes.voices`). */
  readonly voicesVolume: number;
  /** New (drawn, not yet underneath): when a song starts, what a microphone that goes away does, and asking to name a new one. */
  readonly startWhen: StartWhen;
  readonly micGone: MicGone;
  readonly askNewMic: boolean;
}

export interface MicrophonesHost {
  setMic(playerId: number, mic: Mic | null): Promise<void>;
  setInputGain(playerId: number, db: number): Promise<void>;
  setGate(playerId: number, db: number): Promise<void>;
  setMixGain(playerId: number, gain: number): Promise<void>;
  /** Exactly these are open then. */
  testMics(playerIds: readonly number[]): Promise<void>;
  /** The page is closed. */
  stopTests(): Promise<void>;
  /** New: which tested microphone is heard in the speakers, by its MIX; null: none, the others only show their meter. */
  setHeard(playerId: number | null): Promise<void>;
  refreshDevices(): Promise<void>;
  /** About ten seconds; how it goes is in the view. */
  calibrate(playerId: number): Promise<void>;
  stopCalibration(): Promise<void>;
  onMeters: Listen<readonly Meter[]>;
  // New
  setMicName(playerId: number, name: string): Promise<void>;
  setColor(playerId: number, color: MicColor): Promise<void>;
  setMark(playerId: number, mark: MicMark): Promise<void>;
  /** Today it is only measured. */
  setMicDelay(playerId: number, ms: number): Promise<void>;
  /** One after the other. */
  calibrateAll(): Promise<void>;
  setOffTonight(playerId: number, off: boolean): Promise<void>;
  /** Its settings go; the slot is free. */
  forget(playerId: number): Promise<void>;
  /** For every microphone; today each has its own. */
  setDifficulty(difficulty: Difficulty): Promise<void>;
  setVoicesVolume(gain: number): Promise<void>;
  /** GAIN and GATE of this one for all others. */
  copyLoudness(fromPlayerId: number): Promise<void>;
  setStartWhen(when: StartWhen): Promise<void>;
  setMicGone(then: MicGone): Promise<void>;
  setAskNewMic(on: boolean): Promise<void>;
}

// ──── Sound and timing ────

export const VOLUMES = ['master', 'music', 'vocals', 'voices', 'between', 'oneTrack'] as const;
export type VolumeKey = (typeof VOLUMES)[number];

export type OutputGone = 'StandIn' | 'Pause';
export type OutputBack = 'BetweenSongs' | 'Ask';
export type PhoneVolumesLast = 'Song' | 'Changed';

export interface SoundView {
  readonly revision: number;
  /** One output: no preview, no DJ headphones. */
  readonly options: readonly OutputOption[];
  readonly output: ChosenOutput;
  /** Pairs of channels of a device with more than two; null: it has two. */
  readonly channels: { readonly options: readonly OutputOption[]; readonly key: string } | null;
  readonly latencyMs: number;
  readonly syncTestRuns: boolean;
  /** Why the test cannot run now. */
  readonly syncTestBlocked: string | null;
  /** Hold the picture back by the latency. */
  readonly holdPicture: boolean;
  /** 0 to 1 each. */
  readonly volumes: Readonly<Record<VolumeKey, number>>;
  /** For "16 of 666": songs without separate tracks, and all. */
  readonly oneTrackSongs: { readonly count: number; readonly of: number };
  /** For "3 calibrated for HDMI 4 · 1 estimated". */
  readonly micDelays: { readonly calibrated: number; readonly estimated: number };
  /** New (drawn, not yet underneath). */
  readonly outputGone: OutputGone;
  readonly outputBack: OutputBack;
  readonly phoneVolumes: boolean;
  readonly phoneVolumesLast: PhoneVolumesLast;
}

export interface SoundHost {
  chooseOutput(key: string): Promise<void>;
  chooseChannels(key: string): Promise<void>;
  refreshDevices(): Promise<void>;
  setLatency(ms: number): Promise<void>;
  startSyncTest(): Promise<void>;
  stopSyncTest(): Promise<void>;
  setVolume(which: VolumeKey, gain: number): Promise<void>;
  // New
  setHoldPicture(on: boolean): Promise<void>;
  setOutputGone(then: OutputGone): Promise<void>;
  setOutputBack(then: OutputBack): Promise<void>;
  setPhoneVolumes(on: boolean): Promise<void>;
  setPhoneVolumesLast(last: PhoneVolumesLast): Promise<void>;
}

/** What the window asks of the app. */
export interface SettingsWindowHost {
  /** Close, or Esc. */
  close(): void;
}
