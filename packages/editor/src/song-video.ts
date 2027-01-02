/**
 * The song's own video behind the preview's drawing. It only follows: the playhead says where it is, and it never makes a sound.
 * Small differences are made up by going a little faster or slower, as a jump shows; larger ones by a jump.
 */

/** Where the song is. `rate`: times the song's speed while it goes on; 0: it stands, is dragged or is wound backwards. */
export interface Place {
  readonly sec: number;
  readonly rate: number;
}

/** What has to be done to be there. null: nothing. */
export interface Correction {
  readonly jumpTo: number | null;
  readonly playbackRate: number;
}

/** Further away it jumps. In the song's seconds at the normal speed; wound on faster, a jump is worth it only for more. */
const JUMP_SEC = 0.08;
/** Nearer than this is as good as there. */
const NEAR_SEC = 0.015;
/** In this time a small difference is made up. */
const CATCH_UP_SEC = 0.4;
/** The most it goes faster or slower for that. */
const MOST = 0.25;

export function correctionFor(atSec: number, wantedSec: number, rate: number, jumpTakesSec: number): Correction {
  const late = wantedSec - atSec;
  if (!rate) return { jumpTo: Math.abs(late) > NEAR_SEC ? wantedSec : null, playbackRate: 1 };
  // The song goes on while it jumps
  if (Math.abs(late) > JUMP_SEC * Math.max(1, rate)) return { jumpTo: wantedSec + jumpTakesSec * rate, playbackRate: rate };
  const more = Math.abs(late) > NEAR_SEC ? late / CATCH_UP_SEC : 0;
  return { jumpTo: null, playbackRate: rate + Math.max(-MOST * rate, Math.min(MOST * rate, more)) };
}

/** Where in the video a place in the song is, as the TV has it: a gap below zero counts as none. */
export const videoSec = (songSec: number, gapSec: number): number => songSec + Math.max(0, gapSec);

/** A new speed interrupts some web views: smaller steps than this are left out. */
const RATE_STEP = 0.02;
const LONGEST_JUMP_SEC = 0.5;

export class SongVideo {
  readonly #video: HTMLVideoElement;
  readonly #changed: () => void;
  readonly #events = new AbortController();
  #left: readonly string[] = [];
  #isLoaded = false;
  #place: Place = { sec: 0, rate: 0 };
  #gapSec = 0;
  #jumpedAtMs = 0;
  /** It stands where it ran to: after a fast one the picture can be behind the video's own time until it jumps. */
  #isBehind = false;
  /** As the last ones took. */
  #jumpTakesSec = 0.03;

  /** `changed`: there is a picture now, or none any more. */
  constructor(video: HTMLVideoElement, changed: () => void) {
    this.#video = video;
    this.#changed = changed;
    video.muted = true;
    video.defaultMuted = true;
    video.volume = 0;
    video.playsInline = true;
    video.disableRemotePlayback = true;
    video.preload = 'auto';
    const on = (name: keyof HTMLMediaElementEventMap, listener: () => void) => video.addEventListener(name, listener, { signal: this.#events.signal });
    // A file whose picture the web view can't decode may still load, for its sound
    on('loadeddata', () => (video.videoWidth ? this.#loaded() : this.#next()));
    on('error', () => this.#next());
    on('seeked', () => {
      const took = (performance.now() - this.#jumpedAtMs) / 1000;
      if (this.#place.rate) this.#jumpTakesSec = Math.min(LONGEST_JUMP_SEC, (this.#jumpTakesSec + took) / 2);
      // Where it is standing now may have changed meanwhile. While it goes on, the next frame looks anyway
      if (!this.#place.rate) this.#correct();
    });
  }

  /** The first of these addresses that the web view can show; none of them: there is no picture. */
  open(addresses: readonly string[]): void {
    this.#left = addresses;
    this.#next();
  }

  /** There is a picture for this place in the song. */
  get isShown(): boolean {
    return this.#isLoaded && this.#wanted < this.#video.duration;
  }

  set gapSec(gapSec: number) {
    this.#gapSec = gapSec;
    this.#correct();
  }

  follow(place: Place): void {
    this.#place = place;
    this.#correct();
  }

  close(): void {
    this.#events.abort();
    this.#unload();
  }

  get #wanted(): number {
    return videoSec(this.#place.sec, this.#gapSec);
  }

  #next(): void {
    const [address, ...left] = this.#left;
    this.#left = left;
    const wasLoaded = this.#isLoaded;
    this.#unload();
    if (address) this.#video.src = address;
    if (wasLoaded) this.#changed();
  }

  #unload(): void {
    this.#isLoaded = false;
    if (!this.#video.hasAttribute('src')) return;
    this.#video.pause();
    this.#video.removeAttribute('src');
    // Lets the file go
    this.#video.load();
  }

  #loaded(): void {
    this.#isLoaded = true;
    this.#correct();
    this.#changed();
  }

  #correct(): void {
    const video = this.#video;
    if (!this.#isLoaded) return;
    const { rate } = this.#place;
    const goesOn = rate > 0 && this.isShown;
    if (!goesOn && !video.paused) {
      video.pause();
      this.#isBehind = true;
    }
    if (!this.isShown || video.seeking) return;
    const { jumpTo: needed, playbackRate } = correctionFor(video.currentTime, this.#wanted, rate, this.#jumpTakesSec);
    const jumpTo = needed ?? (!goesOn && this.#isBehind ? this.#wanted : null);
    this.#isBehind = false;
    if (goesOn && (Math.abs(video.playbackRate - playbackRate) > RATE_STEP * rate || (playbackRate === rate && video.playbackRate !== rate))) {
      video.playbackRate = playbackRate;
    }
    if (jumpTo !== null) {
      this.#jumpedAtMs = performance.now();
      video.currentTime = Math.min(jumpTo, video.duration);
    }
    // Refused or interrupted: the next frame asks again
    if (goesOn && video.paused) video.play().catch(() => {});
  }
}
