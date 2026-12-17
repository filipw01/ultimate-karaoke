/**
 * The question before a download. An engine that was started to ask first refuses what needs something it doesn't have, and says what. The
 * user is asked, what they accept is downloaded, and the same call is made again. Nothing here is about the editor: the app can use it, with
 * `DownloadDialog`, for its own calls.
 */
import type { EngineClient, EngineDownload, StopStream } from '@uk/engine-client';

export interface Offer {
  /** What was asked for; those that are there already are in `there`. */
  readonly downloads: readonly EngineDownload[];
  readonly there: ReadonlySet<string>;
  /** On its way. null: nobody said yes yet, or it broke off. */
  readonly now: { readonly id: string; readonly percent: number } | null;
  /** Why the last one didn't come. */
  readonly error: string | null;
}

/** What has to be downloaded before the call that failed with this can work. */
export const downloadsOf = (error: unknown): readonly EngineDownload[] =>
  (error && typeof error === 'object' && 'downloads' in error && Array.isArray(error.downloads) ? error.downloads as EngineDownload[] : []);

/** The call that needed a download wasn't made, as the user wanted: nothing to tell them. */
export class DownloadDeclined extends Error {
  constructor(refusal: unknown) {
    super(refusal instanceof Error ? refusal.message : 'Not downloaded', { cause: refusal });
  }
}

export class Downloads {
  /** null: nothing is asked. */
  offer: Offer | null = null;

  readonly #download: EngineClient['streamDownload'];
  readonly #listeners = new Set<() => void>();
  #answer: PromiseWithResolvers<boolean> | null = null;
  #stop: StopStream | null = null;

  constructor(engine: Pick<EngineClient, 'streamDownload'>) {
    this.#download = (id, onEvent) => engine.streamDownload(id, onEvent);
  }

  /** Returns the function that ends it. */
  onOffer(listener: () => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  #put(changes: Partial<Offer> | null): void {
    this.offer = changes && { ...this.offer!, ...changes };
    for (const listener of this.#listeners) listener();
  }

  /** Makes the call; if something has to be downloaded for it, the user is asked, and it is made again once that is there. With a no it fails
   * with `DownloadDeclined`. */
  async withDownloads<T>(call: () => Promise<T>): Promise<T> {
    const got = new Set<string>();
    for (;;) {
      try {
        return await call();
      } catch (error) {
        // One that came and is asked for again isn't the remedy
        const missing = downloadsOf(error);
        if (!missing.length || missing.every(({ id }) => got.has(id))) throw error;
        const isOwn = !this.#answer;
        if (!await this.ask(missing)) throw new DownloadDeclined(error);
        if (isOwn) for (const { id } of missing) got.add(id);
      }
    }
  }

  /** true once all of them are there. Who asks while another question is open gets its answer. */
  ask(downloads: readonly EngineDownload[]): Promise<boolean> {
    if (!this.#answer) {
      this.#answer = Promise.withResolvers();
      this.#put({ downloads, there: new Set(downloads.filter(d => d.installed).map(d => d.id)), now: null, error: null });
    }
    return this.#answer.promise;
  }

  /** The user's yes: one after another. After an error the same again goes on with what is missing. */
  accept(): void {
    if (this.offer && !this.offer.now) this.#next();
  }

  #next(): void {
    const { downloads, there } = this.offer!;
    const next = downloads.find(({ id }) => !there.has(id));
    if (!next) return this.#close(true);
    const { id } = next;
    this.#put({ now: { id, percent: 0 }, error: null });
    this.#stop = this.#download(id, event => {
      if (this.offer?.now?.id !== id) return;
      if (event.phase === 'download') return this.#put({ now: { id, percent: event.percent } });
      this.#stop = null;
      if (event.phase === 'error') return this.#put({ now: null, error: event.message });
      this.#put({ there: new Set(this.offer.there).add(id) });
      this.#next();
    });
  }

  /** The user's no, also while it is downloaded. */
  decline(): void {
    if (this.offer) this.#close(false);
  }

  #close(there: boolean): void {
    const [stop, answer] = [this.#stop, this.#answer];
    this.#stop = null;
    this.#answer = null;
    this.#put(null);
    stop?.();
    answer?.resolve(there);
  }
}

/** "1.3 GB" of these. */
export function sizeText(downloads: readonly EngineDownload[], language?: string): string {
  const mb = downloads.reduce((sum, { bytes }) => sum + bytes, 0) / 1e6;
  const large = mb >= 1000;
  const digits = { minimumFractionDigits: large ? 1 : 0, maximumFractionDigits: large ? 1 : 0 };
  return `${new Intl.NumberFormat(language, digits).format(large ? mb / 1000 : Math.max(1, mb))} ${large ? 'GB' : 'MB'}`;
}
