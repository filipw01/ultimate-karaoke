/**
 * The song in the DJ's headphones: `playback.preview()` of crates/uk-app for the player, the desk's `AudioView` for the faders, the app's
 * library for what is written.
 */
import type { Listen, Meter } from './audio-host.ts';

/** `isLoading` to `lengthSec` are those of `uk_app::playback::PreviewView`, which begins with the song's id. */
export interface PreviewView {
  /** Also while it loads. */
  readonly song: { readonly title: string; readonly artist: string } | null;
  readonly isLoading: boolean;
  readonly isPlaying: boolean;
  /** Between two views the position goes on by itself while it plays. On the clock of `nowSec`. */
  readonly atCoreSec: number;
  readonly positionSec: number;
  /** 0 while it is not known. */
  readonly lengthSec: number;
  /** The song's cover or thumbnail. An address for an `<img>`. */
  readonly picture: string | null;
  /** Its video has a picture; the core draws it into `videoBox`. */
  readonly showsVideo: boolean;
  /** The Game Player takes another song now: none is being sung. */
  readonly canLoad: boolean;
}

export interface PreviewLevels {
  /** The preview before its volume: 0 to 1 (RMS). */
  readonly preview: number;
  /** null: it is off. */
  readonly djMic: Meter | null;
}

export interface PreviewHost {
  toggle(): Promise<void>;
  seek(sec: number): Promise<void>;
  /** The player is empty then. */
  cancelLoad(): Promise<void>;
  /** Its song, to the end of the queue. */
  addToQueue(): Promise<void>;
  /** Its song, on the stage. */
  loadIntoGame(): Promise<void>;
  /** Of the preview's output. */
  setVolume(gain: number): Promise<void>;
  setDjMicVolume(volume: number): Promise<void>;
  /** Not `by_test`: it stays on when a panel closes. */
  toggleDjMic(): Promise<void>;
  onLevels: Listen<PreviewLevels>;
  /** The core's clock now, in seconds. */
  nowSec(): number;
}

/** What the player asks of the app's window. */
export interface PreviewWindow {
  /** The video's box: the core draws its picture there. null: it is gone. */
  videoBox?(box: HTMLElement | null): void;
  /** As "Space", to be told with the button. */
  readonly keys?: { readonly [K in PreviewKey]?: string };
}

export type PreviewKey = 'play' | 'queue' | 'load' | 'volume';
