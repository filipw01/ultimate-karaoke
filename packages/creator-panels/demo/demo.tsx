/** The Creator's windows as the app will mount them, with an engine that only pretends. `?window=storage&lang=pl&theme=light` opens one at once. */
import { render } from '@solidjs/web';
import type { JSX } from '@solidjs/web';
import { Show, createSignal } from 'solid-js';
import '../../../apps/desktop/src/styles/tokens.css';
import '../../../apps/desktop/src/styles/controls.css';
import '../../../apps/desktop/src/styles/layout.css';
import '../../editor/src/style.css';
import '../src/style.css';
import './demo.css';
import { FakeVideoPreview } from '../../editor/demo/fakes.ts';
import { LyricsVersions, SongFormat, StartSong, Storage, UsdbAccount, WorkshopPage, YouTubeSearch } from '../src/index.ts';
import type { Page, PageAction, PageGroup, PageJob } from '../src/index.ts';
import { fillDisk, lyricsOf } from './disk.ts';
import { FakeEngine, VIDEOS, hostOf } from './fakes.ts';

import en from '../../../languages/en.json';
import pl from '../../../languages/pl.json';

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
  // What the app puts into windows of its own
  parts: () => (
    <dialog class="ukc-dialog" ref={el => queueMicrotask(() => el.showModal())} onClose={close}>
      <YouTubeSearch page={page} host={host} words="Band Song" choose={found => tell('choose')(found.url)} />
      <SongFormat page={page} host={host} />
      <UsdbAccount page={page} host={host} ofApp={{ username: 'singer', use: () => engine.setUsdbAccount('singer', 'secret') }} />
    </dialog>
  ),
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

document.documentElement.lang = language;
const app = language === 'pl' ? pl : en;
const t = (key: keyof typeof en, n = 0) => app[key].replace('{0}', String(n));
const [paused, pause] = createSignal(false);
const [running, start] = createSignal(true);
const [removed, remove] = createSignal<string[]>([]);
const action = (id: string, label: string, run: () => void, primary = false): PageAction => ({ id, label, run, primary });
const open = (name: string) => () => setShown(name);
const job = (id: string, name: string, detail: string, more: Partial<PageJob> = {}): PageJob => ({ id, name, detail, actions: [], ...more });
function groups(): PageGroup[] {
  const take = (id: string) => action('remove', t('creator.remove'), () => remove(all => [...all, id]));
  const all: PageGroup[] = [
    { kind: 'running', title: t('creator.now'), actions: [action('pause', t(paused() ? 'creator.continue' : 'creator.pause'), () => pause(!paused()))], jobs: [
      job('1', 'Bohemian Rhapsody · Queen', t('step.notes') + ' · 7 / 8', { progress: { step: 6, count: 8, percent: 60 } }),
    ] },
    { kind: 'attention', title: t('creator.needs_attention'), actions: [], jobs: [
      job('3', 'Roxanne · The Police', t('step.lyrics'), { tone: 'bad', actions: [action('fix', t('fix.title'), open('lyrics'), true), take('3')] }),
    ] },
    { kind: 'queued', title: t('creator.waiting_n', 1), actions: [], jobs: [job('2', 'Jolka, Jolka pamiętasz · Budka Suflera', t('creator.waits_download'), { actions: [take('2')] })] },
    { kind: 'done', title: t('creator.ready_n', 1), actions: [], jobs: [job('4', 'Houdini · Dua Lipa', t('creator.done'), { actions: [action('edit', t('creator.edit'), tell('edit')), take('4')] })] },
  ];
  return all.map(group => ({ ...group, jobs: group.jobs.filter(one => !removed().includes(one.id)) })).filter(group => group.jobs.length);
}

render(() => (
  <>
    <WorkshopPage
      title={t('tv.row_workshop')} light={query.get('theme') === 'light'} groups={groups()}
      make={{ title: t('add.title'), about: said(), actions: [action('start', page.t('create.start'), open('start'), true), action('lyrics', page.t('create.lyrics'), open('lyrics'))] }}
      lines={[
        {
          id: 'engine', title: t('engine.title'), about: t(running() ? 'engine.state_Busy' : 'engine.state_Stopped'), state: running() ? 'good' : 'off',
          actions: [action('engine', t(running() ? 'songbook.stop' : 'songbook.start'), () => start(!running())), action('log', t('engine.log'), tell('log'))],
        },
        { id: 'storage', title: page.t('create.storage'), actions: [action('storage', page.t('create.storage'), open('storage'))] },
        { id: 'parts', title: t('setup.open'), actions: [action('parts', t('setup.open'), open('parts'))] },
      ]}
    />
    <Show when={shown()} keyed>{name => WINDOWS[name]?.()}</Show>
  </>
), document.getElementById('app')!);
