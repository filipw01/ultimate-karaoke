/** A songbook that only pretends: no server, no link. The code's squares are made up and cannot be scanned, unless the page has real ones. */
import type { PublicLink, SongbookHost, SongbookStatus, SongbookView } from '../src/songbook-host.ts';

/** As large as the code of an address: three corners, a white edge, and noise. */
export function madeUpCode(text: string, side = 33): boolean[][] {
  let seed = [...text].reduce((sum, char) => (sum * 31 + char.codePointAt(0)!) >>> 0, 7);
  const corner = (x: number, y: number): boolean | null => {
    const [cx, cy] = [x < 8 ? x : side - 1 - x, y < 8 ? y : side - 1 - y];
    if (cx > 7 || cy > 7 || (x >= 8 && y >= 8)) return null;
    const ring = Math.max(Math.abs(cx - 3), Math.abs(cy - 3));
    return ring !== 2 && ring !== 4;
  };
  const inside = (x: number, y: number) => corner(x, y) ?? ((seed = (seed * 1103515245 + 12345) >>> 0) >> 16 & 1) === 1;
  return Array.from({ length: side + 8 }, (_, y) => Array.from({ length: side + 8 }, (_, x) => x > 3 && y > 3 && x < side + 4 && y < side + 4 && inside(x - 4, y - 4)));
}

export class FakeSongbook implements SongbookHost {
  readonly calls: string[] = [];
  codeOf: (url: string) => boolean[][] = madeUpCode;
  /** In the code. */
  url = '';
  /** The next start fails with this. */
  cannotStart: string | null = null;
  #view: SongbookView = {
    status: { isRunning: false, port: 8090, pinEnabled: false, pin: '4821', autoStart: true, requestsOpen: true, isPublic: false, link: { state: 'off' }, error: null },
    urls: ['http://192.168.1.23:8090', 'http://10.8.0.2:8090'], qr: null, isCodeFullScreen: false,
  };
  readonly #listeners = new Set<(view: SongbookView) => void>();
  readonly #wait: (ms: number) => Promise<void>;

  constructor(wait: (ms: number) => Promise<void> = ms => new Promise(done => setTimeout(done, ms))) {
    this.#wait = wait;
  }

  get view(): SongbookView {
    return this.#view;
  }

  onView(listener: (view: SongbookView) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  /** What changed by itself, for example the link. */
  put(changes: Partial<SongbookStatus>): void {
    const status = { ...this.#view.status, ...changes };
    const urls = this.#view.urls.map(url => url.replace(/\d+$/, String(status.port)));
    const url = !status.isRunning ? null : status.isPublic ? (status.link.state === 'open' ? status.link.url : null) : urls[0]!;
    this.url = url ?? '';
    this.#view = { status, urls, qr: url ? this.codeOf(url) : null, isCodeFullScreen: this.#view.isCodeFullScreen && !!url };
    for (const listener of this.#listeners) listener(this.#view);
  }

  setLink(link: PublicLink): void {
    if (this.#view.status.isRunning && this.#view.status.isPublic) this.put({ link });
  }

  async #do(call: string, changes: Partial<SongbookStatus>): Promise<void> {
    this.calls.push(call);
    this.put(changes);
  }

  async start(): Promise<void> {
    this.calls.push('start');
    await this.#wait(300);
    if (this.cannotStart) {
      const error = this.cannotStart;
      this.cannotStart = null;
      return this.put({ error });
    }
    const { isPublic } = this.#view.status;
    this.put({ isRunning: true, error: null, link: { state: isPublic ? 'connecting' : 'off' } });
    if (isPublic) void this.#wait(2000).then(() => this.setLink({ state: 'open', url: 'https://nothing-of-this-is-real.trycloudflare.com' }));
  }

  async stop(): Promise<void> {
    this.calls.push('stop');
    await this.#wait(300);
    this.put({ isRunning: false, link: { state: 'off' } });
  }

  setPublic = (isPublic: boolean) => this.#do(`setPublic ${isPublic}`, { isPublic });
  setPinEnabled = (pinEnabled: boolean) => this.#do(`setPinEnabled ${pinEnabled}`, { pinEnabled });
  regeneratePin = () => this.#do('regeneratePin', { pin: String(1000 + (Number(this.#view.status.pin) * 7 + 13) % 9000) });
  setRequestsOpen = (requestsOpen: boolean) => this.#do(`setRequestsOpen ${requestsOpen}`, { requestsOpen });
  setAutoStart = (autoStart: boolean) => this.#do(`setAutoStart ${autoStart}`, { autoStart });
  setCodeFullScreen = async (isCodeFullScreen: boolean) => {
    this.calls.push(`setCodeFullScreen ${isCodeFullScreen}`);
    this.#view = { ...this.#view, isCodeFullScreen };
    this.put({});
  };
  setPort = (port: number) => this.#do(`setPort ${port}`, { port });
}
