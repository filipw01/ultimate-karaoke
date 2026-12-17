/** The panels as the app will mount them, with a core that only pretends. Nothing is heard. `?panel=output` shows only that one. */
import { render } from '@solidjs/web';
import type { JSX } from '@solidjs/web';
import { For, Show, createSignal } from 'solid-js';
import '../../../apps/desktop/src/styles/tokens.css';
import '../../../apps/desktop/src/styles/controls.css';
import '../../../apps/desktop/src/styles/layout.css';
import '../src/style.css';
import './demo.css';
import { AudioInput, AudioOutput, GameDisplays, GamePlayer, TITLES } from '../src/index.ts';
import type { Page, Place, TextKey } from '../src/index.ts';
import { DUET, FakeStage, SONG } from './fake-stage.ts';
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
  const calls = [desk, screens, stage].flatMap(one => one.calls.splice(0));
  if (calls.length) setSaid(calls.join(' · '));
}, 100);
const stage = new FakeStage(() => performance.now(), desk);
stage.picture = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 9"><linearGradient id="a" x2="1" y2="1"><stop stop-color="#7a3b2e"/><stop offset="1" stop-color="#1d6b5c"/></linearGradient><rect width="16" height="9" fill="url(#a)"/></svg>')}`;
const [player, setPlayer] = createSignal(stage.view);
stage.onView(view => setPlayer(() => view));
const [asked, setAsked] = createSignal('');
setInterval(() => {
  const now = performance.now();
  desk.hear(now);
  stage.tick();
  stage.hear(desk.heard(now, stage.view.singers.map(singer => singer.playerId)));
}, 50);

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

function Player() {
  const [open, setOpen] = createSignal(true);
  const [place, setPlace] = createSignal<Place | null>(query.get('panel') === 'player' ? { x: 16, y: 260 } : null);
  return (
    <Show when={open()} fallback={<button type="button" class="button" onClick={() => setOpen(true)}>Game Player</button>}>
      <GamePlayer
        page={page} view={player()} players={audio().input.players} volume={audio().output.game.gain} host={stage}
        window={{
          openDisplays: () => setAsked('open Game Displays'), assignVoices: thenPlay => setAsked(`assign the voices${thenPlay ? ', then play' : ''}`),
          close: () => setOpen(false), place: place(), moved: to => { setPlace(to); setAsked(`moved to ${Math.round(to.x)}, ${Math.round(to.y)}`); },
          keys: { play: 'Ctrl+P', stop: 'Ctrl+E' },
        }}
      />
    </Show>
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
      <div class="choices">
        {act('Load a song', () => { stage.load(SONG); setTimeout(() => stage.loaded(), 1500); })}
        {act('Load a duet', () => { stage.load(DUET); setTimeout(() => stage.loaded(), 1500); })}
        {act('A load that hangs', () => stage.load(SONG))}
        {act('Displays open or closed', () => { stage.displaysOpen = !stage.displaysOpen; stage.tell(); })}
        {act('One screen', () => { stage.isSingleScreen = !stage.isSingleScreen; stage.tell(); })}
        {act('Four singers', () => { stage.players = [1, 2, 3, 4].map(id => ({ playerId: id, display: id > 2 ? 2 : 1, voice: null })); stage.tell(); })}
        {act('The singers changed', () => { stage.unconfirmed = !stage.unconfirmed; stage.tell(); })}
        {act('Two tracks', () => { stage.hasTracks = !stage.hasTracks; stage.tell(); })}
        {act('Speed falls back', () => stage.dropSpeed())}
        {act('The next one is refused', () => { stage.refuses = 'The player does not answer'; })}
      </div>
      <p class="told muted small">{said()}{asked() && ` · The card asks: ${asked()}`}</p>
      <div class="panels">
        <For each={PANELS.filter(panel => (query.get('panel') ?? panel.id) === panel.id)}>{panel => <Frame title={page.t(panel.title)}>{panel.show()}</Frame>}</For>
      </div>
      <Show when={(query.get('panel') ?? 'player') === 'player'}><Player /></Show>
    </div>
  );
}

Object.assign(globalThis, { demo: { desk, screens, stage, setLanguage } });
render(() => <Demo />, document.getElementById('app')!);
