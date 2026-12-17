/**
 * How evenly a display draws during a song, as Ultrastar DJ's `FrameMonitor`. After a song that this computer could not draw smoothly the DJ
 * is told that "Reduce effects" can help. Nothing is switched by itself.
 */
import type { PlaybackState } from './core.ts';
import type { GameMessage } from './messages.ts';

/** A frame later than this is a stutter that is seen: under 20 a second. */
const SLOW_FRAME_MS = 50;
/** Gaps this long are pauses, as of a hidden window. */
const PAUSE_MS = 1000;
/** About ten seconds at 60 a second, less on a slower screen. */
const ENOUGH_FRAMES = 300;

/** Of one display during one song. */
export interface FrameCounts {
  readonly frames: number;
  readonly slow: number;
}

/** At least one frame in twenty was a stutter. */
export const struggled = ({ frames, slow }: FrameCounts): boolean => frames >= ENOUGH_FRAMES && slow * 20 >= frames;

const IN_SONG: readonly PlaybackState[] = ['Countdown', 'Playing', 'Paused'];

export class FrameMonitor {
  readonly #tell: (counts: FrameCounts) => void;
  #inSong = false;
  #last: number | null = null;
  #frames = 0;
  #slow = 0;

  /** `tell` gets the counts after each song of which something was drawn. */
  constructor(tell: (counts: FrameCounts) => void) {
    this.#tell = tell;
  }

  /** Every message of the core, as `receive`. */
  receive(message: GameMessage): void {
    if (message.type !== 'stage') return;
    const inSong = IN_SONG.includes(message.state);
    if (message.state === 'Countdown' && !this.#inSong) this.#frames = this.#slow = 0;
    if (this.#inSong && !inSong) {
      const counts = { frames: this.#frames, slow: this.#slow };
      this.#frames = this.#slow = 0;
      if (counts.frames) this.#tell(counts);
    }
    this.#inSong = inSong;
  }

  /** After each frame: the time the animation frame was called with, and whether the next one is asked for already (`isMoving`). What comes
   * after a rest is not late. */
  drawn(atMs: number, goesOn: boolean): void {
    const gap = this.#last === null ? 0 : atMs - this.#last;
    this.#last = goesOn ? atMs : null;
    if (!this.#inSong || gap <= 0 || gap >= PAUSE_MS) return;
    this.#frames++;
    if (gap > SLOW_FRAME_MS) this.#slow++;
  }
}
