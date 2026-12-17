/** A song in the headphones that only pretends: a clock and a level that is made up. */
import type { PreviewHost, PreviewLevels, PreviewView } from '../src/preview-host.ts';
import type { Meter } from '../src/audio-host.ts';

type Desk = Pick<PreviewHost, 'setDjMicVolume'> & { setPreviewVolume(gain: number): Promise<void>; toggleDjMic(byTest: boolean): Promise<void> };

const EMPTY: PreviewView = { song: null, isLoading: false, isPlaying: false, atCoreSec: 0, positionSec: 0, lengthSec: 0, picture: null, showsVideo: false, canLoad: true };

export class FakePreview implements PreviewHost {
  readonly calls: string[] = [];
  /** The next command is refused with this. */
  refuses: string | null = null;
  #view = EMPTY;
  readonly #now: () => number;
  readonly #desk: Desk;
  readonly #listeners = new Set<(view: PreviewView) => void>();
  readonly #levels = new Set<(levels: PreviewLevels) => void>();

  constructor(now: () => number, desk: Desk) {
    this.#now = now;
    this.#desk = desk;
  }

  get view(): PreviewView {
    return this.#view;
  }

  onView(listener: (view: PreviewView) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  onLevels = (listener: (levels: PreviewLevels) => void) => {
    this.#levels.add(listener);
    return () => void this.#levels.delete(listener);
  };

  nowSec = (): number => this.#now() / 1000;

  put(changes: Partial<PreviewView>): void {
    const { isPlaying, atCoreSec, positionSec, lengthSec } = this.#view;
    const now = isPlaying ? Math.min(lengthSec, positionSec + this.nowSec() - atCoreSec) : positionSec;
    this.#view = { ...this.#view, positionSec: now, atCoreSec: this.nowSec(), ...changes };
    for (const listener of this.#listeners) listener(this.#view);
  }

  load(song: NonNullable<PreviewView['song']>, picture: string | null): void {
    this.put({ ...EMPTY, canLoad: this.#view.canLoad, song, picture, isLoading: true });
  }

  loaded(lengthSec = 215): void {
    if (this.#view.isLoading) this.put({ isLoading: false, isPlaying: true, positionSec: 0, lengthSec });
  }

  /** 20 times a second. */
  hear(djMic: Meter | null): void {
    const sec = this.nowSec();
    const preview = this.#view.isPlaying ? 0.35 + 0.25 * Math.sin(sec * 7) * Math.sin(sec * 1.3) : 0;
    for (const listener of this.#levels) listener({ preview, djMic });
  }

  async #do(call: string, changes: Partial<PreviewView> = {}): Promise<void> {
    this.calls.push(call);
    if (this.refuses) {
      const error = new Error(this.refuses);
      this.refuses = null;
      throw error;
    }
    this.put(changes);
  }

  toggle = () => this.#do('toggle', { isPlaying: !this.#view.isPlaying });
  seek = (sec: number) => this.#do(`seek ${sec.toFixed(1)}`, { positionSec: sec });
  cancelLoad = () => this.#do('cancelLoad', { ...EMPTY, canLoad: this.#view.canLoad });
  addToQueue = () => this.#do('addToQueue');
  loadIntoGame = () => this.#do('loadIntoGame');
  setVolume = (gain: number) => this.#desk.setPreviewVolume(gain);
  setDjMicVolume = (volume: number) => this.#desk.setDjMicVolume(volume);
  toggleDjMic = () => this.#desk.toggleDjMic(false);
}
