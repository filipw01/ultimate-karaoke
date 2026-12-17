/**
 * The song on stage, as the Game Player card needs it. It comes from three places of crates/uk-app: `stage.view()` (state, speed, position),
 * `playback.view()` (loading, tracks, pictures) and the app's party (song, singers, marks, guest). What is allowed is decided there, in
 * `uk_core::playback`; the card only asks.
 */
import type { Listen, Meter, PlayerView } from './audio-host.ts';

/** As `uk_core::playback::PlaybackState`. */
export type PlaybackState = 'Idle' | 'Loaded' | 'Preview' | 'Countdown' | 'Playing' | 'Paused' | 'Score';

/** As `uk_core::game::LyricsHiding`, in the order of the slider. */
export const LYRICS_HIDING = ['None', 'LastWord', 'EveryThirdWord', 'EveryOtherWord', 'AllButFirstWord', 'All'] as const;
export type LyricsHiding = (typeof LYRICS_HIDING)[number];

export interface GamePlayerView {
  /** Higher is newer. */
  readonly revision: number;
  readonly state: PlaybackState;
  /** The one that is loaded. null while another is on its way. */
  readonly song: StageSong | null;
  readonly loading: { readonly title: string; readonly artist: string } | null;
  /** A song that ran to its end is loaded again before it can be shown or played. */
  readonly busy: boolean;

  /** Also true in single-screen mode, whose display opens with the song. */
  readonly anyDisplayOpen: boolean;
  readonly isSingleScreen: boolean;

  readonly playButton: 'Play' | 'Pause' | 'Resume';
  readonly canPlay: boolean;
  readonly canGetReady: boolean;
  readonly canHome: boolean;
  readonly canStop: boolean;
  /** Forward, while it plays or is paused. */
  readonly canSkip: boolean;
  /** A long intro or break is ahead or runs. */
  readonly canSkipToLyrics: boolean;

  /** 3, 2, 1, else 0: the numbers on the displays. */
  readonly countdown: number;
  readonly speedDrop: number;
  /** null: no song is being sung. */
  readonly position: StagePosition | null;

  readonly speed: number;
  /** It sets the speed: the DJ cannot. */
  readonly speedRound: boolean;
  readonly lyricsHiding: LyricsHiding;

  /** The song's picture, or its backdrop while it runs without a video. An address for an `<img>`. */
  readonly picture: string | null;
  /** The video is on the displays now; the app draws it into `videoBox`. */
  readonly showsVideo: boolean;
  /** 0 to 1 each. null: the song has one track. */
  readonly tracks: { readonly vocals: number; readonly instrumental: number } | null;

  /** Who sings: with a microphone, on an open display, and in a duet with a voice. */
  readonly singers: readonly StageSinger[];
  readonly duet: { readonly canAssign: boolean; /** The players changed since the voices were assigned. */ readonly unconfirmed: boolean } | null;
}

export interface StageSong {
  readonly title: string;
  readonly artist: string;
  /** Of a duet, from the file. */
  readonly voice1: string | null;
  readonly voice2: string | null;
  readonly isFavourite: boolean;
  readonly isBroken: boolean;
  readonly requestedBy: { readonly guest: string; /** Before the app was started again. */ readonly isFromBefore: boolean } | null;
}

/** Between two views it goes on with `speed` while it runs. */
export interface StagePosition {
  /** On the clock of `nowSec`. */
  readonly atCoreSec: number;
  readonly clockSec: number;
  readonly running: boolean;
  readonly timeline: { readonly startSec: number; readonly endSec: number };
}

export interface StageSinger {
  readonly playerId: number;
  readonly display: 1 | 2;
  /** −1: both. null: not a duet. */
  readonly voice: 0 | 1 | -1 | null;
}

/** From the `AudioView`. */
export type SingerMix = Pick<PlayerView, 'id' | 'name' | 'color' | 'mixGain' | 'mixMuted'>;

export interface Levels {
  /** The song before its volume: 0 to 1 (RMS). */
  readonly song: number;
  readonly mics: readonly Meter[];
}

export interface GamePlayerHost {
  home(): Promise<void>;
  getReady(): Promise<void>;
  play(): Promise<void>;
  pause(): Promise<void>;
  resume(): Promise<void>;
  stop(): Promise<void>;
  cancelLoad(): Promise<void>;
  /** On the song's clock, as `clockSec`. Never back. */
  skipTo(clockSec: number): Promise<void>;
  /** 10 s. */
  skipForward(): Promise<void>;
  skipToLyrics(): Promise<void>;
  setSpeed(speed: number): Promise<void>;
  setSpeedRound(on: boolean): Promise<void>;
  setLyricsHiding(hiding: LyricsHiding): Promise<void>;
  /** Of the game's output. */
  setVolume(gain: number): Promise<void>;
  setTrackGains(vocals: number, instrumental: number): Promise<void>;
  setMixGain(playerId: number, gain: number): Promise<void>;
  setMixMuted(playerId: number, muted: boolean): Promise<void>;
  setFavourite(favourite: boolean): Promise<void>;
  setBroken(broken: boolean): Promise<void>;
  onLevels: Listen<Levels>;
  /** The core's clock now, in seconds. */
  nowSec(): number;
}

/** What the card asks of the app's window. */
export interface GamePlayerWindow {
  /** Opens the Game Displays panel. */
  openDisplays(): void;
  /** Asks who sings which voice. With `thenPlay` the song starts once that is answered. */
  assignVoices(thenPlay: boolean): void;
  /** The card is put away; the app opens it again from its sidebar. */
  close(): void;
  /** Where the DJ has put it, in the window; null: never moved. */
  readonly place: Place | null;
  /** Keep it for the next time. */
  moved(place: Place): void;
  /** The video's box: the core draws its picture there. null: it is gone. */
  videoBox?(box: HTMLElement | null): void;
  /** As "Ctrl+P", to be told with the button. */
  readonly keys?: { readonly [K in PlayerKey]?: string };
}

export type PlayerKey = 'home' | 'getReady' | 'play' | 'stop' | 'skipForward' | 'skipToLyrics' | 'volume';

export interface Place {
  readonly x: number;
  readonly y: number;
}
