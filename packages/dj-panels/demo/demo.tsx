/** The panels as the app will mount them, with a core that only pretends. Nothing is heard. `?panel=output` shows only that one. */
import { render } from '@solidjs/web';
import type { JSX } from '@solidjs/web';
import { For, Show, createSignal } from 'solid-js';
import '../../../apps/desktop/src/styles/tokens.css';
import '../../../apps/desktop/src/styles/controls.css';
import '../../../apps/desktop/src/styles/layout.css';
import '../src/style.css';
import './demo.css';
import { AudioInput, AudioOutput, GameDisplays, TITLES } from '../src/index.ts';
import type { Page, TextKey } from '../src/index.ts';
import { FakeDesk, FakeDisplays } from './fakes.ts';

const languages = import.meta.glob<Record<string, string>>('../languages/*.json', { import: 'default', eager: true });
const codes = Object.keys(languages).map(path => path.slice(-7, -5));
const query = new URLSearchParams(location.search);

const [language, setLanguage] = createSignal(query.get('lang') ?? 'en');
const [said, setSaid] = createSignal('');
const page: Page = {
  t: (key, ...args) => languages[`../languages/${language()}.json`]![key]!.replace(/\{(\d)\}/g, (_, i) => String(args[i])),
  tip: text => text,
  failed: error => setSaid(`Refused: ${error instanceof Error ? error.message : String(error)}`),
};

const desk = new FakeDesk();
const [audio, setAudio] = createSignal(desk.view);
desk.onView(view => setAudio(() => view));
const screens = new FakeDisplays();
const [displays, setDisplays] = createSignal(screens.view);
screens.onView(view => setDisplays(() => view));
setInterval(() => {
  const calls = [desk, screens].flatMap(one => one.calls.splice(0));
  if (calls.length) setSaid(calls.join(' · '));
}, 100);
setInterval(() => desk.hear(performance.now()), 50);

const PANELS: readonly { id: string; title: TextKey; show: () => JSX.Element }[] = [
  { id: 'output', title: TITLES.audioOutput, show: () => <AudioOutput page={page} view={audio().output} host={desk} playing={{ Game: 'Idle', Preview: 'Playing' }} /> },
  { id: 'input', title: TITLES.audioInput, show: () => <AudioInput page={page} view={audio()} host={desk} /> },
  { id: 'displays', title: TITLES.gameDisplays, show: () => <GameDisplays page={page} view={displays()} players={audio().input.players} host={screens} /> },
];

function Frame(props: { title: string; children: JSX.Element }) {
  const [open, setOpen] = createSignal(true);
  return (
    <section class="frame">
      <div class="head">
        <span class="title ellipsis">{props.title}</span>
        <button type="button" class="button" onClick={() => setOpen(now => !now)}>{open() ? 'Close' : 'Open'}</button>
      </div>
      <Show when={open()}><div class="body">{props.children}</div></Show>
    </section>
  );
}

function Demo() {
  const act = (name: string, run: () => void) => <button type="button" class="button" onClick={run}>{name}</button>;
  return (
    <div class="demo">
      <div class="choices">
        <select onChange={event => setLanguage(event.currentTarget.value)}><For each={codes}>{code => <option selected={code === language()}>{code}</option>}</For></select>
        {act('Light or dark', () => { document.documentElement.dataset['theme'] = document.documentElement.dataset['theme'] === 'light' ? 'dark' : 'light'; })}
        {act('Pull or plug a microphone', () => desk.plug(desk.devices.length > 1 ? desk.devices.slice(1) : ['USB Mic', 'USB Mic (2)']))}
        {act('Pull the speakers', () => desk.plug(desk.devices, desk.speakers.slice(1)))}
        {act('Song begins or ends', () => { const runs = !desk.view.input.inSong; desk.setInSong(runs); screens.setInSong(runs); })}
        {act('Pull or plug the projector', () => screens.plug(screens.view.screenCount > 1 ? 1 : 2))}
        {act('No display is open', () => desk.blockSyncTest('Open a display first: the test flashes on it'))}
        {act('The next calibration hears nothing', () => { desk.hearsNothing = true; })}
        {act('The next microphone does not open', () => { desk.cannotOpen = true; })}
        {act('The next command is refused', () => { desk.refuses = 'Another player has this microphone'; })}
      </div>
      <p class="told muted small">{said()}</p>
      <div class="panels">
        <For each={PANELS.filter(panel => (query.get('panel') ?? panel.id) === panel.id)}>{panel => <Frame title={page.t(panel.title)}>{panel.show()}</Frame>}</For>
      </div>
    </div>
  );
}

Object.assign(globalThis, { demo: { desk, screens, setLanguage } });
render(() => <Demo />, document.getElementById('app')!);
