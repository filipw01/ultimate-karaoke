import { fakeSongs } from './songs.ts';
import { Songs } from '../src/library/songs.tsx';
import { fakeRoom } from './room.ts';
/**
 * The settings window over a TV picture, with a core that only pretends. Nothing is heard.
 * `?page=sound` opens on that page, `?lang=pl` in Polish, `?still` keeps the meters at the drawing's moment, `?calls` shows what the window asked.
 */
import { render } from '@solidjs/web';
import { Show, createSignal, createEffect } from 'solid-js';
import '../../../apps/desktop/src/styles/tokens.css';
import '../../../apps/desktop/src/styles/controls.css';
import '../../dj-panels/src/style.css';
import '../src/style.css';
import './demo.css';
import { fill } from '../../dj-panels/demo/texts.ts';
import { PAGES, SettingsWindow } from '../src/index.ts';
import type { Page, SettingsPage, TextKey } from '../src/index.ts';
import { FakeSettings } from './fake-settings.ts';

const languages = import.meta.glob<Record<TextKey, string>>('../languages/*.json', { import: 'default', eager: true });
const query = new URLSearchParams(location.search);
const initial = query.get('lang') === 'pl' ? 'pl' : 'en';
const core = new FakeSettings();
const room = fakeRoom(core.calls, initial);
const language = () => room.language.view.language;
createEffect(language, code => { document.documentElement.lang = code; });
const start = PAGES.find(page => page === query.get('page')) ?? 'microphones';
const still = query.has('still');

const [said, setSaid] = createSignal('');
const page: Page = {
  t: (key, ...args) => fill(languages[`../languages/${language()}.json`]![key], args, language()),
  tip: text => room.language.view.tooltips ? text : undefined,
  failed: error => setSaid(`Refused: ${error instanceof Error ? error.message : String(error)}`),
};

const [mics, setMics] = createSignal(core.micsView);
core.onMics(view => setMics(() => view));
const [sound, setSound] = createSignal(core.soundView);
core.onSound(view => setSound(() => view));
const [open, setOpen] = createSignal(true);
const host = { close: () => setOpen(false) };
setInterval(() => {
  core.hear(performance.now(), still);
  const calls = core.calls.splice(0);
  if (calls.length) setSaid(calls.join(' · '));
}, 50);

if (query.has('library')) {
  document.documentElement.dataset['theme'] = query.get('theme') === 'light' ? 'light' : 'dark';
  const library = fakeSongs(core.calls,initial);
  render(() => <><Songs page={page} host={library} /><Show when={query.has('calls')}><p class="demo-calls">{said()}</p></Show></>, document.getElementById('app')!);
} else render(() => (
  <>
    <div class="demo-tv"><p>Houdini</p></div>
    <Show when={open()} fallback={<button type="button" class="demo-open" onClick={() => setOpen(true)}>⚙</button>}>
      <SettingsWindow {...room} page={page} host={host} start={start as SettingsPage} microphones={{ view: mics(), host: core }} sound={{ view: sound(), host: core }} />
    </Show>
    <Show when={query.has('calls')}><p class="demo-calls">{said()}</p></Show>
  </>
), document.getElementById('app')!);
