/** The microphone: which one, how loud, and that it is open only while something uses it. */
import type { EditorVoices, Microphone, MicrophoneMessage } from './audio.ts';
import { errorText } from './desk.ts';
import type { Desk } from './desk.ts';

export interface MicState {
  readonly microphones: readonly Microphone[];
  /** Chosen by the user; null: the system's. */
  readonly micId: string | null;
  /** 0 to 2. */
  readonly micGain: number;
  readonly micOpen: 'no' | 'opening' | 'yes';
}

export interface Level {
  /** 0 to 1. */
  readonly now: number;
  /** The loudest of the last moments. */
  readonly peak: number;
  /** Too loud a moment ago: it is distorted. */
  readonly overloaded: boolean;
}

const QUIET: Level = { now: 0, peak: 0, overloaded: false };
const WARNING_MS = 900;
const PEAK_FALLS = 0.92;

/** It is for one at a time: singing along or recording. */
export class MicrophoneUse {
  level: Level = QUIET;

  readonly #desk: Desk;
  readonly #voices: EditorVoices;
  readonly #now: () => number;
  readonly #levelListeners = new Set<() => void>();
  readonly #end: () => void;
  #use: { readonly heard: (message: MicrophoneMessage) => void; readonly lost: () => void } | null = null;
  /** What the core has open, and what is to be. */
  #open: string | null = null;
  #wanted: string | null = null;
  #changing: Promise<void> | null = null;
  /** While a passage is recorded the core lets nobody change it. */
  #busy: Promise<unknown> = Promise.resolve();
  #overloadedMs = -Infinity;

  constructor(desk: Desk, voices: EditorVoices, now: () => number) {
    this.#desk = desk;
    this.#voices = voices;
    this.#now = now;
    this.#end = voices.onMicrophone(message => this.#hear(message));
  }

  /** Returns the function that ends it. */
  onLevel(listener: () => void): () => void {
    this.#levelListeners.add(listener);
    return () => this.#levelListeners.delete(listener);
  }

  #setLevel(level: Level): void {
    this.level = level;
    for (const listener of this.#levelListeners) listener();
  }

  #hear(message: MicrophoneMessage): void {
    if (message.lost) return void this.#lost();
    if (message.overloaded) this.#overloadedMs = this.#now();
    this.#setLevel({
      now: message.level, peak: Math.max(message.level, this.level.peak * PEAK_FALLS), overloaded: this.#now() - this.#overloadedMs < WARNING_MS,
    });
    if (this.#open) this.#use?.heard(message);
  }

  /** Opens it for this use. false: there is none, or it doesn't open; the user is told. */
  async take(use: { readonly heard: (message: MicrophoneMessage) => void; readonly lost: () => void }): Promise<boolean> {
    this.#use = use;
    this.#desk.set({ micOpen: 'opening' });
    const microphones = await this.refresh();
    if (this.#use !== use) return false;
    const { micId } = this.#desk.state();
    const chosen = microphones.find(mic => mic.id === micId) ?? standard(microphones);
    if (!chosen) {
      this.release();
      this.#desk.tell('editor.mic_none');
      return false;
    }
    return this.#change(chosen.id, use);
  }

  isUsedBy(use: object): boolean {
    return this.#use === use;
  }

  release(): void {
    this.#use = null;
    void this.#change(null);
  }

  /** The ones there are now. */
  async refresh(): Promise<readonly Microphone[]> {
    const microphones = await this.#voices.microphones().catch(() => []);
    if (!this.#desk.closed()) this.#desk.set({ microphones });
    return microphones;
  }

  async choose(id: string): Promise<void> {
    this.#desk.set({ micId: id });
    if (this.#use) await this.#change(id, this.#use);
  }

  setGain(micGain: number): void {
    this.#desk.set({ micGain });
    if (this.#open) this.#voices.setGain(micGain).catch(() => {});
  }

  /** Nothing is changed before this is over. */
  during(work: Promise<unknown>): void {
    this.#busy = work.catch(() => {});
  }

  /** One after the other, and only to what is wanted last. */
  async #change(id: string | null, use = this.#use): Promise<boolean> {
    this.#wanted = id;
    this.#changing ??= this.#follow().finally(() => {
      this.#changing = null;
    });
    await this.#changing;
    return id !== null && this.#open === id && this.#use === use;
  }

  async #follow(): Promise<void> {
    while (this.#wanted !== this.#open) {
      await this.#busy;
      const wanted = this.#wanted;
      if (wanted === this.#open) break;
      try {
        if (wanted === null) {
          await this.#voices.closeMicrophone();
        } else {
          this.#desk.set({ micOpen: 'opening' });
          await this.#voices.openMicrophone(wanted, this.#desk.state().micGain);
        }
        this.#open = wanted;
      } catch (error) {
        this.#open = null;
        if (wanted === null || this.#wanted !== wanted) continue;
        this.#desk.tell('editor.mic_failed', errorText(error));
        this.#giveUp();
      }
    }
    if (!this.#open) this.#setLevel(QUIET);
    this.#desk.set({ micOpen: this.#open ? 'yes' : 'no' });
  }

  #giveUp(): void {
    const use = this.#use;
    this.#use = null;
    this.#wanted = null;
    use?.lost();
  }

  /** Unplugged: the system's takes its place. */
  async #lost(): Promise<void> {
    const gone = this.#open;
    this.#open = null;
    this.#setLevel(QUIET);
    const use = this.#use;
    if (!use || gone === null) return;
    this.#wanted = null;
    this.#desk.set({ micOpen: 'opening' });
    await this.#busy;
    const next = standard((await this.refresh()).filter(mic => mic.id !== gone));
    if (this.#use !== use || this.#wanted !== null) return;
    this.#desk.set({ micId: null });
    if (next && await this.#change(next.id, use)) return this.#desk.tell('editor.mic_replaced', next.name);
    if (this.#use !== use) return;
    this.#giveUp();
    this.#desk.set({ micOpen: 'no' });
    this.#desk.tell('editor.mic_lost');
  }

  close(): void {
    this.#end();
    this.release();
  }
}

const standard = (microphones: readonly Microphone[]): Microphone | undefined => microphones.find(mic => mic.isDefault) ?? microphones[0];
