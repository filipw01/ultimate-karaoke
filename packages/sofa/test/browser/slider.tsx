import { Songs } from '../../src/library/songs.tsx';
import { fakeSongs } from '../../demo/songs.ts';
import polish from '../../languages/pl.json?raw';
import { fakeRoom } from '../../demo/room.ts';
/** Sliders of each kind, and the settings window with a core that answers at once. */
import { render } from '@solidjs/web';
import { Show, createSignal } from 'solid-js';
import { fill } from '../../demo/texts.ts';
import { FakeSettings } from '../../demo/fake-settings.ts';
import { INPUT_GAIN, LATENCY, MIX } from '../../src/slider.ts';
import type { SettingsPage } from '../../src/settings-host.ts';
import type { Page, TextKey } from '../../src/texts.ts';
import { Sofa } from '../../src/ui/context.tsx';
import { SettingsPlace } from '../../src/ui/settings-place.tsx';
import { Slider } from '../../src/ui/slider.tsx';

declare global {
  var TEXTS: Readonly<Record<TextKey, string>>;
  var ready: boolean;
  var test: unknown;
}

const said: string[] = [];
const pl: typeof TEXTS = JSON.parse(polish);
const page: Page = { t: (key, ...args) => {
  const language = room.language.view.language;
  return fill((language === 'pl' ? pl : TEXTS)[key], args, language);
}, tip: text => text, failed: error => void said.push(String(error)) };
const inputs: string[] = [];
const [values, setValues] = createSignal<Record<string, number>>({ beside: -2, above: -2, mix: 1, off: 100 });
const input = (name: string) => (value: number) => {
  inputs.push(`${name} ${value}`);
  setValues(now => ({ ...now, [name]: value }));
};

const core = new FakeSettings(() => Promise.resolve());
const room = fakeRoom(core.calls);
const [mics, setMics] = createSignal(core.micsView);
core.onMics(view => setMics(() => view));
const [sound, setSound] = createSignal(core.soundView);
core.onSound(view => setSound(() => view));
const [placeShown, showPlace] = createSignal<SettingsPage | null>(null);

const [library,showLibrary] = createSignal(false);
const songs = fakeSongs([]);
render(() => (
  <Sofa page={page}>
    <Show when={library()}><div style={{height:"700px"}}><Songs host={songs} page={page}/></div></Show>
    <div style={{ width: '600px', 'font-size': '20px', padding: '20px', display: 'grid', gap: '30px' }}>
      <div id="beside" style={{ display: 'flex' }}><Slider name="Gain" scale={INPUT_GAIN} value={values()['beside']!} onInput={input('beside')} /></div>
      <div id="above" style={{ display: 'flex', width: '200px' }}><Slider name="Gate" scale={INPUT_GAIN} value={values()['above']!} onInput={input('above')} valueAt="above" /></div>
      <div id="mix" style={{ display: 'flex' }}><Slider name="Mix" scale={MIX} value={values()['mix']!} onInput={input('mix')} /></div>
      <div id="off" style={{ display: 'flex' }}><Slider name="Off" scale={LATENCY} value={values()['off']!} onInput={input('off')} disabled /></div>
    </div>
    <Show when={placeShown()}>
      <div class="demo-place"><SettingsPlace {...room} page={page} shown={placeShown()!} show={showPlace} microphones={{ view: mics(), host: core }} sound={{ view: sound(), host: core }} /></div>
    </Show>
  </Sofa>
), document.getElementById('app')!);

globalThis.test = {
  showLibrary, songs,
  set: (name: string, value: number) => setValues(now => ({ ...now, [name]: value })),
  value: (name: string) => values()[name],
  inputs: () => inputs.splice(0),
  calls: () => core.calls.splice(0),
  said: () => said.splice(0),
  open: (start: SettingsPage | null) => showPlace(start),
  core, room,
};
globalThis.ready = true;
