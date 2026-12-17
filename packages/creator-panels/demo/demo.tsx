/** The Creator's windows as the app will mount them, with an engine that only pretends. `?window=storage&lang=pl&theme=light` opens one at once. */
import { render } from '@solidjs/web';
import type { JSX } from '@solidjs/web';
import { For, Show, createSignal } from 'solid-js';
import '../../../apps/desktop/src/styles/tokens.css';
import '../../../apps/desktop/src/styles/controls.css';
import '../../../apps/desktop/src/styles/layout.css';
import '../../editor/src/style.css';
import '../src/style.css';
import './demo.css';
import { FakeVideoPreview } from '../../editor/demo/fakes.ts';
import { LyricsVersions, SongFormat, StartSong, Storage, UsdbAccount, YouTubeSearch } from '../src/index.ts';
import type { Page } from '../src/index.ts';
import { fillDisk, lyricsOf } from './disk.ts';
import { FakeEngine, VIDEOS, hostOf } from './fakes.ts';

const own = import.meta.glob<Record<string, string>>('../languages/*.json', { import: 'default', eager: true });
const ofEditor = import.meta.glob<Record<string, string>>('../../editor/languages/{en,pl}.json', { import: 'default', eager: true });
const query = new URLSearchParams(location.search);
const language = query.get('lang') ?? 'en';
document.documentElement.dataset['theme'] = query.get('theme') ?? 'dark';
const texts: Readonly<Record<string, string>> = { ...ofEditor[`../../editor/languages/${language}.json`], ...own[`../languages/${language}.json`] };
const page: Page = { language, t: (key, ...args) => texts[key]!.replace(/\{(\d)\}/g, (_, i) => String(args[i])) };

const engine = new FakeEngine();
engine.videos = VIDEOS;
engine.lyrics = lyricsOf(query.get('found') !== 'no');
fillDisk(engine);
const video = new FakeVideoPreview(() => performance.now());
const [said, setSaid] = createSignal('');
const tell = (what: string) => (...about: unknown[]) => void engine.calls.push([what, ...about.map(one => (typeof one === 'object' ? JSON.stringify(one) : one))].join(' '));
setInterval(() => {
  const calls = [engine, video].flatMap(one => one.calls.splice(0));
  if (calls.length) setSaid(calls.join(' · '));
  // What takes time in the engine takes a moment here
  if (calls.some(call => call.startsWith('start '))) setTimeout(() => video.loaded(), 400);
  if (calls.some(call => call.startsWith('downloadYouTubeAudio'))) {
    setTimeout(() => engine.download?.progress(60), 400);
    setTimeout(() => engine.download?.done(), 1500);
  }
  if (calls.some(call => call.startsWith('streamExtractVocals'))) {
    setTimeout(() => engine.separation?.({ phase: 'separating', message: '', percent: 40 }), 400);
    setTimeout(() => engine.separation?.({ phase: 'done', message: '' }), 1500);
  }
}, 100);
const host = hostOf(engine, { videoPreview: video, openLink: tell('link'), openFolder: tell('folder') });

const [shown, setShown] = createSignal(query.get('window'));
const close = () => void setShown(null);
const names = { artist: 'ABBA', title: 'Honey' };
const WINDOWS: Record<string, () => JSX.Element> = {
  start: () => (
    <StartSong
      page={page} host={host} folders={[{ path: '/songs', label: 'Songs' }, { path: '/party', label: 'Party' }]} opened={tell('opened')} queued={tell('queued')} close={close}
    />
  ),
  lyrics: () => (
    <LyricsVersions
      page={page} host={host} session="new" {...names} use={version => tell('use')(version.id)} close={close}
      match={{ asked: names, found: { artist: 'Somebody Else', title: 'Honey', album: '', duration: null, id: 13 }, same_artist: false, same_title: true }}
    />
  ),
  storage: () => <Storage page={page} host={host} open="library" deleted={tell('deleted')} close={close} />,
};

render(() => (
  <>
    <div class="demo-picture" />
    <div class="demo">
      <div class="choices">
        <For each={Object.keys(WINDOWS)}>{name => <button type="button" class="button" onClick={() => setShown(name)}>{name}</button>}</For>
      </div>
      <p class="told small">{said()}</p>
      <div class="right"><YouTubeSearch page={page} host={host} words="Band Song" choose={found => tell('choose')(found.url)} /></div>
      <div class="right"><SongFormat page={page} host={host} /></div>
      <div class="right"><UsdbAccount page={page} host={host} ofApp={{ username: 'singer', use: () => engine.setUsdbAccount('singer', 'secret') }} /></div>
      <Show when={shown()} keyed>{name => WINDOWS[name]?.()}</Show>
    </div>
  </>
), document.getElementById('app')!);
