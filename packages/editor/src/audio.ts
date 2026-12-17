/**
 * The editor's sound. The app implements it with the Rust core: the page plays nothing, records nothing and has no clock of
 * its own for what is heard. Moments of the song are in ms of the song, moments of the clock in ms of `performance.now()`:
 * the app turns the core's time into that once (spikes/s4-editor-audio/app/ui/playhead.js: the quickest of twenty pings).
 *
 * A call is refused by a rejected promise; its message is shown to the user.
 */
import type { Peaks } from '@uk/editor-view';

/** What is heard: the song's vocals, the vocals with the cleanup ranges muted or sung again, or the full mix. */
export type Source = 'vocals' | 'edited' | 'original';

/**
 * Where the song is. About 20 of them a second while it plays, and one at once after every jump: play, pause, a seek,
 * another speed, a loop set or removed, the song's end. Two times, because both lie ahead by the length of the sound buffer.
 */
export interface PlaybackMessage {
  readonly playing: boolean;
  /** `positionMs` is heard at this moment. */
  readonly atMs: number;
  readonly positionMs: number;
  /** 1 is as recorded. */
  readonly speed: number;
  /** The loop the core plays in, so the page goes round at the right moment. */
  readonly loop: SongRange | null;
  /** Counts the jumps. */
  readonly jump: number;
  /** The last jump is heard at this moment; until then the message before it holds. */
  readonly jumpAtMs: number;
}

export interface SongRange {
  readonly startMs: number;
  readonly endMs: number;
}

/** The notes as tones and the metronome: played with the song to the sample, and through its speed and loop. */
export interface AudioPlan {
  readonly tones: readonly NoteTone[];
  readonly clicks: readonly Click[];
}

/** A triangle wave. Notes of two singers may overlap. */
export interface NoteTone extends SongRange {
  /** MIDI number, 60 = C4. */
  readonly pitch: number;
}

export interface Click {
  readonly atMs: number;
  /** The first beat of a measure: a higher click. */
  readonly accent: boolean;
}

/** Loudness, 0 to 1 each. */
export interface Mix {
  readonly source: Source;
  readonly song: number;
  readonly tones: number;
  readonly clicks: number;
}

export interface EditorAudio {
  /** Loads the song, paused at its start. `addresses`: the engine's, for the sources the song has. */
  open(song: { readonly sessionId: string; readonly addresses: Addresses }): Promise<{ readonly durationMs: number }>;
  close(): Promise<void>;
  /** Returns the function that ends it. */
  onMessage(listener: (message: PlaybackMessage) => void): () => void;

  play(): Promise<void>;
  pause(): Promise<void>;
  /** Plays on from there if it was playing. */
  seek(ms: number): Promise<void>;
  /** Playback enters the loop when it gets there and then goes round; it doesn't jump into it. */
  setLoop(loop: SongRange | null): Promise<void>;
  /** 0.25 to 1; the pitch stays. */
  setSpeed(speed: number): Promise<void>;
  setMix(mix: Mix): Promise<void>;
  /** Replaces the one before, also while the song plays. */
  setPlan(plan: AudioPlan): Promise<void>;

  /** The playhead is dragged: a grain of the song and the tones there sound again and again. null: it was let go; what
   * played before plays on from there. */
  scrub(ms: number | null): Promise<void>;
  /** One pitch by itself: for `lengthMs`, or until the next call. null: silence. */
  tone(pitch: number | null, lengthMs?: number): Promise<void>;

  /** The waveform of a source. */
  peaks(source: Source): Promise<Peaks>;
  /** The engine wrote this source anew (the edited vocals), or it is gone. */
  reload(source: Source, address: string | null): Promise<void>;
}

export type Addresses = { readonly [S in Source]?: string };

export const SPEEDS: readonly number[] = [0.25, 0.5, 0.75, 1];
