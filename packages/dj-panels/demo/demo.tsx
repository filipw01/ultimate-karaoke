/** The panels as the app will mount them, with a core that only pretends. Nothing is heard. `?panel=sessions` shows only that one. */
import { render } from '@solidjs/web';
import type { JSX } from '@solidjs/web';
import { For, Show, createSignal } from 'solid-js';
import '../../../apps/desktop/src/styles/tokens.css';
import '../../../apps/desktop/src/styles/controls.css';
import '../../../apps/desktop/src/styles/layout.css';
import '../src/style.css';
import './demo.css';
import { FullScreenCode, ScoreCharts, SessionPill, SessionSummary, Sessions, Songbook, TITLES } from '../src/index.ts';
import type { Page, TextKey } from '../src/index.ts';
import { FakeSessions } from './fake-sessions.ts';
import { FakeSongbook } from './fake-songbook.ts';
import { fill } from './texts.ts';

const languages = import.meta.glob<Record<string, string>>('../languages/*.json', { import: 'default', eager: true });
const codes = Object.keys(languages).map(path => path.slice(-7, -5));
const query = new URLSearchParams(location.search);

const [language, setLanguage] = createSignal(query.get('lang') ?? 'en');
const [said, setSaid] = createSignal('');
const page: Page = {
  t: (key, ...args) => fill(languages[`../languages/${language()}.json`]![key]!, args, language()),
  tip: text => text,
  failed: error => setSaid(`Refused: ${error instanceof Error ? error.message : String(error)}`),
};

const songbook = new FakeSongbook();
const [guests, setGuests] = createSignal(songbook.view);
songbook.onView(view => setGuests(() => view));
const sessions = new FakeSessions();
const [party, setParty] = createSignal(sessions.view);
sessions.onView(view => setParty(() => view));
/** Over the window: a session's summary, or the charts. */
const [over, setOver] = createSignal<number | 'charts' | null>(null);
const [asked, setAsked] = createSignal('');
const PANELS: readonly { id: string; title: TextKey; show: () => JSX.Element }[] = [
  { id: 'songbook', title: TITLES.songbook, show: () => <Songbook page={page} view={guests()} host={songbook} /> },
  {
    id: 'sessions', title: TITLES.sessions,
    show: () => <Sessions page={page} view={party()} host={sessions} window={{ openSummary: setOver, openCharts: () => setOver('charts') }} />,
  },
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
        {act('The songbook cannot start', () => { songbook.cannotStart = 'Cannot listen on port 8090: the address is in use'; })}
      </div>
      <div class="choices">
        {act('Sing a song', () => sessions.sing())}
        {act('Sing 40 songs', () => sessions.sing(40))}
        {act('A phone names player 2', () => sessions.setSingers(party().singers.map(one => (one.playerId === 2 ? { ...one, name: 'Robert' } : one))))}
        {act('No microphones', () => sessions.setSingers([]))}
        {act('Nothing was ever sung', () => sessions.forget())}
        <Show when={party().open}>{open => <SessionPill page={page} session={open()} openPanel={() => setAsked('open the panel')} />}</Show>
      </div>
      <p class="told muted small">{said()}{asked() && ` · The card asks: ${asked()}`}</p>
      <div class="panels">
        <For each={PANELS.filter(panel => (query.get('panel') ?? panel.id) === panel.id)}>{panel => <Frame title={page.t(panel.title)}>{panel.show()}</Frame>}</For>
      </div>
      <Show when={over() === 'charts'}><ScoreCharts page={page} view={party()} host={sessions} close={() => setOver(null)} /></Show>
      <Show when={[...party().past, ...(party().open ? [party().open!] : [])].find(session => session.id === over())}>
        {session => <SessionSummary page={page} session={session()} host={sessions} close={() => setOver(null)} />}
      </Show>
      <Show when={guests().isCodeFullScreen && guests().qr}>
        {qr => (
          <FullScreenCode
            page={page} qr={qr()} url={songbook.url} pin={guests().status.pinEnabled ? guests().status.pin : null} close={() => void songbook.setCodeFullScreen(false)}
          />
        )}
      </Show>
    </div>
  );
}

Object.assign(globalThis, { demo: { songbook, sessions, setLanguage } });
render(() => <Demo />, document.getElementById('app')!);
