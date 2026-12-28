/** The places "Songs" and "Settings", in a box where the app has them: under the row, above the foot. */
import { render } from '@solidjs/web';
import { Show, createSignal } from 'solid-js';
import { FakeSettings } from '../../demo/fake-settings.ts';
import { fakePlace } from '../../demo/place.ts';
import { fakeRoom } from '../../demo/room.ts';
import { fill } from '../../demo/texts.ts';
import polish from '../../languages/pl.json?raw';
import type { OpenSong } from '../../src/library/songs-page.tsx';
import { SongsPlace } from '../../src/library/songs-page.tsx';
import type { SettingsPage } from '../../src/settings-host.ts';
import type { Page, TextKey } from '../../src/texts.ts';
import { SettingsPlace } from '../../src/ui/settings-place.tsx';

declare global {
  var TEXTS: Readonly<Record<TextKey, string>>;
  var ready: boolean;
  var test: unknown;
}

const pl: typeof TEXTS = JSON.parse(polish);
const [language, setLanguage] = createSignal('en');
const said: string[] = [];
const page: Page = {
  t: (key, ...args) => fill((language() === 'pl' ? pl : TEXTS)[key], args, language()), tip: text => text, failed: error => void said.push(String(error)),
};
const place = fakePlace(said);
const [opened, open] = createSignal<OpenSong | undefined>(undefined);
const [settings, showSettings] = createSignal<SettingsPage | undefined>(undefined);
const [isShown, setShown] = createSignal(true);
const steps: (() => boolean)[] = [];
const core = new FakeSettings(() => Promise.resolve());
const room = fakeRoom(core.calls);

render(() => (
  <div style={{ position: 'fixed', inset: '0', background: '#0d0b1a', color: '#fff', 'font-size': 'min(1.5vw, 2.667vh)' }}>
    <div id="place" style={{ position: 'absolute', left: '3em', right: '3em', top: '5em', bottom: '4.5em' }}>
      <Show
        when={settings()}
        fallback={<Show when={isShown()}><SongsPlace page={page} host={place.host} opened={opened()} open={song => open(song)} onBack={step => void steps.push(step)} /></Show>}
      >
        {shown => <SettingsPlace {...room} page={page} shown={shown()} show={showSettings} microphones={{ view: core.micsView, host: core }} sound={{ view: core.soundView, host: core }} />}
      </Show>
    </div>
  </div>
), document.getElementById('app')!);

globalThis.test = {
  setLanguage, open, showSettings, said: () => said.splice(0), host: place.host, setPeople: place.setPeople, setMost: place.setMost,
  /** As the app's Esc: the last one that was made is asked first. */
  back: () => steps.toReversed().some(step => step()),
  /** The list as it is when one comes to it. */
  anew: () => {
    showSettings(undefined);
    open(undefined);
    setShown(false);
    steps.splice(0);
    place.setMost(4);
    void place.host.changeQuery({ search: '', searchIn: 'All', rating: null, language: null, genre: null, decade: null, tag: null, sourceIds: null, sortBy: 'Title', descending: false });
    setTimeout(() => setShown(true));
  },
};
globalThis.ready = true;
