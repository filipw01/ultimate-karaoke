import type { ShortcutGroup } from './shortcuts.ts';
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
  /** For a singer who has not chosen their own on the phone (D13). */
  readonly defaultDifficulty: Difficulty;
  /** All microphones together in the speakers (as `volumes.voices`). */
  readonly voicesVolume: number;
  /** New: when a song starts (built underneath), and asking to name a new microphone. */
  readonly startWhen: StartWhen;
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
  /** For a singer who has not chosen; each singer's own stays theirs. */
  setDefaultDifficulty(difficulty: Difficulty): Promise<void>;
  setVoicesVolume(gain: number): Promise<void>;
  /** GAIN and GATE of this one for all others. */
  copyLoudness(fromPlayerId: number): Promise<void>;
  setStartWhen(when: StartWhen): Promise<void>;
  setAskNewMic(on: boolean): Promise<void>;
}

// ──── Sound and timing ────

/** Music and Original singer are the values a song starts with; Music between songs at 0 % is off. */
export const VOLUMES = ['master', 'music', 'vocals', 'voices', 'between'] as const;
export type VolumeKey = (typeof VOLUMES)[number];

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
  /** For "3 calibrated for HDMI 4 · 1 estimated". */
  readonly micDelays: { readonly calibrated: number; readonly estimated: number };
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
}

/** What the window asks of the app. */
export interface SettingsWindowHost {
  /** Close, or Esc. */
  close(): void;
}

import type { LyricsHiding } from '@uk/dj-panels/src/player-host.ts';
import type { SongbookView, SongbookHost } from '@uk/dj-panels/src/songbook-host.ts';

export interface Panel<V, H> { readonly view: V; readonly host: H }
export interface GameView {
  lyricsHiding: LyricsHiding;
  hideNotes: boolean;
  hidePoints: boolean;
  speedRound: boolean;
  gridLines: boolean;
  players: readonly { id: number; name: string }[];
  newSongsFor: readonly number[];
}
export interface GameHost {
  setLyricsHiding(value: LyricsHiding): Promise<void>;
  setHideNotes(on: boolean): Promise<void>;
  setHidePoints(on: boolean): Promise<void>;
  setSpeedRound(on: boolean): Promise<void>;
  changeSettings(change: { gridLines: boolean }): Promise<void>;
  setNewSongsFor(ids: number[]): Promise<void>;
}
export interface VideoView { reduceEffects: boolean; lightTheme: boolean }
export interface VideoHost { changeSettings(change: Partial<VideoView>): Promise<void> }
export type PhonesView = SongbookView;
export type PhonesHost = SongbookHost;
export const COLUMNS = ['Artist','Year','Language','Genre','Tags','Edition','Creator','Bpm','Rating','Source','Media','Plays','Ratings','Liked','Accuracy'] as const;
export type Column = typeof COLUMNS[number];
export interface LibrarySettings { columns: readonly Column[]; showBroken: boolean; showBlacklisted: boolean }
export interface SongsView extends LibrarySettings {
  sources: readonly { id: string; path: string; enabled: boolean; available: boolean; songs: number }[];
  scanning: { songs: number; files: number } | null;
}
export interface SongsHost {
  changeSettings(change: Partial<LibrarySettings>): Promise<void>;
  addSource(): Promise<void>;
  setSourceEnabled(id: string, enabled: boolean): Promise<void>;
  openSourceFolder(id: string): Promise<void>;
  removeSource(id: string): Promise<void>;
  rescanSource(id: string): Promise<void>;
}
export interface RoomPanels {
  making: Panel<MakingView, MakingHost>;
  log: Panel<LogView, LogHost>;
  online: Panel<OnlineView, OnlineHost>;
  language: Panel<LanguageView, LanguageHost>;
  shortcuts: { readonly groups: readonly ShortcutGroup[] };
  game: Panel<GameView, GameHost>;
  video: Panel<VideoView, VideoHost>;
  phones: Panel<PhonesView, PhonesHost>;
  songs: Panel<SongsView, SongsHost>;
}

export type LanguageCode = 'en' | 'pl';
export interface LanguageView { language: LanguageCode; tooltips: boolean }
export interface LanguageHost {
  chooseLanguage(code: LanguageCode): Promise<void>;
  changeSettings(change: { tooltips: boolean }): Promise<void>;
}
export interface LogView { crashes: number; canTakeOver: boolean; restartNeeded: boolean }
export interface LogHost {
  openTodaysLog(): Promise<void>;
  openLogFolder(): Promise<void>;
  openDataFolder(): Promise<void>;
  openCrashReports(): Promise<void>;
  openEngineLog(): Promise<void>;
  backUp(): Promise<void>;
  restore(): Promise<void>;
  takeOverUltrastarDj(): Promise<void>;
  importProjects(): Promise<void>;
  quit(): Promise<void>;
}
export type Account = 'app' | 'engine';
export type TextsMode = 'Loaded' | 'Favourites' | 'All';
export interface OnlineView {
  accounts: Record<Account, string | null>;
  enabled: boolean;
  syncing: boolean;
  mode: TextsMode;
  paused: boolean;
  folder: string | null;
  progress: string;
  version: string | null;
  updateTo: string | null;
  updating: boolean;
}
export interface OnlineHost {
  login(account: Account, name: string, password: string): Promise<void>;
  logout(account: Account): Promise<void>;
  useAppLogin(): Promise<void>;
  setEnabled(on: boolean): Promise<void>;
  syncUsdb(full: boolean): Promise<void>;
  stopSync(): Promise<void>;
  setTextsMode(mode: TextsMode): Promise<void>;
  setPaused(on: boolean): Promise<void>;
  chooseTextsFolder(): Promise<void>;
  resetTextsFolder(): Promise<void>;
  showTextsFolder(): Promise<void>;
  updateYtDlp(): Promise<void>;
}
export interface MakingSettings {
  videoHeight: number;
  audioFormat: 'mp3' | 'ogg';
  language: string;
  auto: boolean;
  everyMin: number;
  micId: string | null;
  micGain: number;
  tolerance: number;
  pitchLine: boolean;
  hidden: readonly string[];
}
export interface MakingView extends MakingSettings {
  folder: string;
  running: boolean;
  paused: boolean;
  languages: readonly { value: string; label: string }[];
  microphones: readonly { value: string; label: string }[];
}
export interface MakingHost {
  changeSettings(change: Partial<MakingSettings>): Promise<void>;
  chooseFolder(): Promise<void>;
  setRunning(on: boolean): Promise<void>;
  setPaused(on: boolean): Promise<void>;
  openModelDownloads(): Promise<void>;
  openStorage(): Promise<void>;
}
