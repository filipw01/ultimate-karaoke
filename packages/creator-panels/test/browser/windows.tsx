/** The Creator's windows with an engine that only pretends. `test.show` puts one on the page. */
import { render } from '@solidjs/web';
import type { JSX } from '@solidjs/web';
import { FakeVideoPreview } from '../../../editor/demo/fakes.ts';
import { fillDisk, lyricsOf } from '../../demo/disk.ts';
import { DOWNLOAD, FakeEngine, VIDEOS, hostOf } from '../../demo/fakes.ts';
import type { Page } from '../../src/index.ts';
import { Workshop, LyricsVersions, SongFormat, StartSong, Storage, UsdbAccount, YouTubeSearch } from '../../src/index.ts';

declare global {
  var TEXTS: Readonly<Record<string, string>>;
  var ready: boolean;
  var test: unknown;
}

const page: Page = { language: 'en', t: (key, ...args) => TEXTS[key]!.replace(/\{(\d)\}/g, (_, i) => String(args[i])) };
let engine = new FakeEngine();
let video = new FakeVideoPreview(() => 0);
const told: string[] = [];
const tell = (what: string) => (...about: unknown[]) => void told.push([what, ...about.map(one => (typeof one === 'object' ? JSON.stringify(one) : one))].join(' '));
let agrees = true;
let takeAway = () => {};

const host = (withPreview = true) => hostOf(engine, { ...(withPreview && { videoPreview: video }), openLink: tell('link'), openFolder: tell('folder') }, () => agrees);
const close = () => {
  tell('close')();
  queueMicrotask(() => takeAway());
};
const WINDOWS: Record<string, (options: Record<string, unknown>) => JSX.Element> = {
  workshop: () => <Workshop title="Workshop" settings={<span>Engine</span>} add={[{ label: 'Add', run: tell('add') }]}
    groups={[{ kind: 'running', title: 'Now', actions: [{ label: 'Pause', run: tell('pause') }], jobs: [
      { id: 'song', name: 'Song', detail: 'Notes', actions: [], select: tell('select'), progress: { step: 2, count: 5, percent: 40 } },
    ] }]} />,
  start: options => <StartSong page={page} host={host()} opened={tell('opened')} queued={tell('queued')} close={close} {...options} />,
  youtube: ({ withPreview, ...options }) => <YouTubeSearch page={page} host={host(withPreview !== false)} choose={found => tell('choose')(found.url)} {...options} />,
  lyrics: ({ refuses, ...options }) => (
    <LyricsVersions
      page={page} host={host()} session="p9" artist="ABBA" title="Honey" close={close}
      use={version => {
        tell('use')(version.id);
        if (refuses) throw new Error('The song is being made');
      }}
      {...options}
    />
  ),
  usdb: ({ ofApp }) => <UsdbAccount page={page} host={host()} ofApp={ofApp ? { username: 'singer', use: () => engine.setUsdbAccount('singer', 'x') } : undefined} />,
  format: () => <SongFormat page={page} host={host()} />,
  storage: options => <Storage page={page} host={host()} deleted={tell('deleted')} close={close} {...options} />,
  // As the app's window to add songs: a dialog of its own around the results
  inDialog: options => (
    <dialog id="around" ref={el => queueMicrotask(() => el.showModal())}><YouTubeSearch page={page} host={host()} choose={found => tell('choose')(found.url)} {...options} /></dialog>
  ),
};

globalThis.test = {
  told,
  get engine() { return engine; },
  get video() { return video; },
  lyricsOf,
  missing: () => void (engine.missing = [DOWNLOAD]),
  agree: (yes: boolean) => void (agrees = yes),
  show(name: string, options: Record<string, unknown> = {}, before: (engine: FakeEngine) => void = () => {}) {
    takeAway();
    engine = new FakeEngine();
    engine.videos = VIDEOS;
    engine.lyrics = lyricsOf(true);
    if (name === 'storage') fillDisk(engine);
    video = new FakeVideoPreview(() => 0);
    agrees = true;
    told.length = 0;
    before(engine);
    const end = render(() => WINDOWS[name]!(options), document.getElementById('app')!);
    takeAway = () => {
      end();
      takeAway = () => {};
    };
  },
  /** As if the user had chosen it in the system's window. */
  choose(input: HTMLInputElement, name: string, content: string) {
    const files = new DataTransfer();
    files.items.add(new File([content], name));
    input.files = files.files;
    input.dispatchEvent(new Event('change', { bubbles: true }));
  },
};
globalThis.ready = true;
