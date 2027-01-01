/**
 * The editor's sound. The app implements it with the Rust core: the page plays nothing, records nothing and has no clock of
 * its own for what is heard. Moments of the song are in ms of the song, moments of the clock in ms of `performance.now()`:
 * the app turns the core's time into that once (spikes/s4-editor-audio/app/ui/playhead.js: the quickest of twenty pings).
 *
 * This file is the agreement between the page and the core; whoever changes it changes it here. For both sides:
 *
 * - Calls take effect in the order they are made, also when the page doesn't wait for one before the next.
 * - A call is refused by a rejected promise; its message is shown to the user.
 * - Nothing but `open` and `close` is called before `open` has resolved, or after it was refused.
 * - `core-audio.ts` is the page's side of it: the names of the core's commands, their order, the two clocks, rows of numbers as bytes.
 */
import type { Peaks, PitchTrack } from '@uk/editor-view';

/** What is heard: the song's vocals, the vocals with the cleanup ranges muted or sung again, or the full mix. */
export type Source = 'vocals' | 'edited' | 'original';
/** What can be played: also the music without the voice. The engine listens only to the others. */
export type MixSource = Source | 'instrumental';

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
  /** The loop the core goes round in, so the page does so at the right moment. null also when it plays on behind the loop. */
  readonly loop: SongRange | null;
  /** Counts the jumps: every one of those above, however short the way. Going round in the loop is none. */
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

/** A triangle wave. Notes of two singers may overlap. One that is under way when playback starts there sounds for its rest. */
export interface NoteTone extends SongRange {
  /** MIDI number, 60 = C4. */
  readonly pitch: number;
}

export interface Click {
  readonly atMs: number;
  /** The first beat of a measure: a higher click. */
  readonly accent: boolean;
}

/** Loudness, 0 to 1 each: what the samples are multiplied by; for tones and clicks how far they swing. */
export interface Mix {
  /** Changes without a gap while it plays. One that isn't loaded yet may take a moment; until then the one before is heard. */
  readonly source: MixSource;
  /** 0 when the song is muted: tones and clicks stay. */
  readonly song: number;
  readonly tones: number;
  readonly clicks: number;
}

export interface EditorAudio {
  /** Loads the song, paused at its start. `addresses`: the engine's, for the sources the song has, at least one. `durationMs`: of
   * the longest. One that can't be read is as if it weren't there, as long as another can. */
  open(song: { readonly sessionId: string; readonly addresses: Addresses }): Promise<{ readonly durationMs: number }>;
  close(): Promise<void>;
  /** Returns the function that ends it. */
  onMessage(listener: (message: PlaybackMessage) => void): () => void;

  /** From where it stands; at the song's end from the start. It stops by itself at the end. */
  play(): Promise<void>;
  pause(): Promise<void>;
  /** Plays on from there if it was playing. */
  seek(ms: number): Promise<void>;
  /** From before the loop, playback enters it and then goes round; started behind it, it plays on to the song's end. If it is
   * already behind the loop when this is called, it goes to the loop's start. */
  setLoop(loop: SongRange | null): Promise<void>;
  /** 0.25 to 1; the pitch stays. */
  setSpeed(speed: number): Promise<void>;
  setMix(mix: Mix): Promise<void>;
  /** Replaces the one before, also while the song plays. */
  setPlan(plan: AudioPlan): Promise<void>;

  /** The playhead is dragged: a grain of the song sounds again and again, and the plan's tones that cover this moment are held.
   * null: it was let go; if it played before, it plays on from there. */
  scrub(ms: number | null): Promise<void>;
  /** One pitch by itself, as loud as the mix's tones, also while the song is paused: for `lengthMs`, or until the next call. Another
   * pitch takes its place without a click. null: silence. */
  tone(pitch: number | null, lengthMs?: number): Promise<void>;

  /** The waveform of a source. One that isn't in memory is loaded first, which may take a second. */
  peaks(source: MixSource): Promise<Peaks>;
  /** The engine wrote this source anew (the edited vocals), or it is gone. Position, loop, speed, mix and plan stay; a short gap is
   * fine. Wait for it before this source is chosen or its waveform asked for. */
  reload(source: MixSource, address: string | null): Promise<void>;
}

export const SOURCES: readonly Source[] = ['vocals', 'edited', 'original'];

export type Addresses = { readonly [S in MixSource]?: string };

export const SPEEDS: readonly number[] = [0.25, 0.5, 0.75, 1];

// ──── What is sung ────

/**
 * The vocals' pitch and the microphone, for the pitch line, the vocal trace, singing along and recording a passage again.
 *
 * The pitch that is compared with the notes is the one the game scores: found, smoothed and rounded by the core. The page only draws it on
 * the notes as they are at that moment; it counts no points.
 */
export interface EditorVoices {
  /** The pitch of a whole source as it is, for the thin line. */
  pitchLine(source: Source): Promise<PitchTrack>;
  /** The same in whole notes, smoothed, as a singer's bar would show it. */
  vocalTrace(source: Source): Promise<PitchTrack>;

  /** The ones there are now; the page asks again before it offers them. */
  microphones(): Promise<readonly Microphone[]>;
  /** Opens it, or another one in its place. It is open only while the editor uses it. `gain`: 0 to 2, 1 is as it comes. */
  openMicrophone(id: string, gain: number): Promise<void>;
  setGain(gain: number): Promise<void>;
  closeMicrophone(): Promise<void>;
  /** About 30 a second while one is open. Returns the function that ends it. */
  onMicrophone(listener: (message: MicrophoneMessage) => void): () => void;

  /**
   * Plays from `leadInMs` of the song before the passage and records the passage, with the microphone that is open, at `speed` (as
   * `setSpeed`; the one set before is there again afterwards). Before the song's start the lead-in is silence, and the playback
   * messages count from below zero: `playing` with a negative `positionMs`, so the page can count down.
   *
   * Resolves at the passage's end with a WAV file of exactly its length divided by the speed, the microphone's and the output's delay
   * taken out, or after `stopRecording` with what there is by then; null if it was thrown away. A take with gaps is refused. The
   * song stands at the passage's end then. Meanwhile every other call that plays something is refused.
   */
  record(passage: SongRange, leadInMs: number, speed: number): Promise<Blob | null>;
  stopRecording(options: { readonly keep: boolean }): Promise<void>;
  /** The last take by itself, as it was sung, as loud as the mix's song: resolves when it was heard or stopped. false: stops it. The core
   * keeps one take until the next recording or `close`. Playing the song stops it as well. */
  playTake(play: boolean): Promise<void>;
}

export interface Microphone {
  /** Each side of a two-channel dongle has its own. */
  readonly id: string;
  readonly name: string;
  readonly isDefault: boolean;
}

export interface MicrophoneMessage {
  /** 0 to 1. */
  readonly level: number;
  readonly overloaded: boolean;
  /** What the game would score: MIDI number, smoothed, whole but for a half between two notes; null: nobody sings. null also while a passage is recorded. */
  readonly note: number | null;
  /** The same as it was sung right then, with its fraction. */
  readonly pitch: number | null;
  /** What the singer heard of the song when they sang this: all delays are taken out. null while it doesn't play. */
  readonly songMs: number | null;
  /** It was unplugged; this is the last message. */
  readonly lost: boolean;
}

/** All the editor asks of the core. */
export type EditorSound = EditorAudio & EditorVoices;
