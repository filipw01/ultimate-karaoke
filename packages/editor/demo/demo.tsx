/** The editor as the app will mount it, with an engine and a sound that only pretend. Nothing is heard and nothing is kept. */
import { render } from '@solidjs/web';
import { For, Show, createSignal } from 'solid-js';
import '../../../apps/desktop/src/styles/tokens.css';
import '../../../apps/desktop/src/styles/controls.css';
import '../../../apps/desktop/src/styles/layout.css';
import '../src/style.css';
import './demo.css';
import { Editor } from '../src/index.ts';
import type { EditorHost, Translate } from '../src/index.ts';
import { FakeAudio, FakeEngine, FakeVideoPreview, WHISPER, WORD_MODEL, draftWith, madeUpPeaks, madeUpPitches, madeUpVoice, memorySettings, songOf } from './fakes.ts';

const charts = import.meta.glob<string>('../../../fixtures/charts/*.txt', { query: '?raw', import: 'default', eager: true });
const languages = import.meta.glob<Record<string, string>>('../languages/*.json', { import: 'default', eager: true });
/** The app's: the game's drawing in the preview asks for some. */
const ofTheApp = import.meta.glob<Record<string, string>>('../../../languages/*.json', { import: 'default', eager: true });

/** The lines of a small fixture again and again, so there is something to scroll; pitches counted from C4 become MIDI numbers. */
function longer(text: string, times: number, every: number): string {
  const sections = text.trimEnd().replace(/\nE$/, '').split(/\n(?=P\d$)/m);
  return `${sections.map(section => {
    const lines = section.split('\n');
    const isLine = (line: string) => /^[:*FRG-] ?\d/.test(line);
    const body = lines.filter(isLine);
    const shifted = (by: number) => body.map(line => line.replace(/^(.) (\d+)(?: (\d+) (\d+))?/, (_, type, start, length, pitch) =>
      `${type} ${+start + by}${length ? ` ${length} ${+pitch < 30 ? +pitch + 60 : pitch}` : ''}`));
    return [...lines.filter(line => !isLine(line)), ...Array.from({ length: times }, (_, i) => shifted(i * every)).flat()].join('\n');
  }).join('\n')}\nE`;
}

const SECONDS = 180;
const names = Object.keys(charts).map(path => path.split('/').at(-1)!.replace('.txt', '')).sort();
const engine = new FakeEngine(Object.fromEntries(names.map(name =>
  [name, songOf(longer(charts[`../../../fixtures/charts/${name}.txt`]!.replace('#BPM', '#TAGS:Draft\n#BPM'), 60, 40), SECONDS)])));

// Every song: lyrics under another name, and lines that aren't sure, too long or not sung about
engine.queued = draftWith({
  low_confidence: { syllables: 5, share: 0.1, lines: [{ line: 4, start_ms: 3500, syllables: 4, low: 3, confidence: 0.08 }] },
  lines: { count: 60, median: 4, longest: 4, long: [{ line: 7, start_ms: 5500, syllables: 3 }] },
  voice: { sung_sec: 90, without_note_sec: 8, notes_without_voice: 0, longest_gap: { start_ms: 123_000, end_ms: 130_500 } },
}, {
  asked: { artist: 'Band', title: 'Song' }, found: { artist: 'Band (tribute)', title: 'Song', album: '', duration: 200, id: 1 }, same_artist: false, same_title: true,
});

/** Takes the models away, so "Recognize the words" has to ask. */
const forget = () => (engine.missing = [WORD_MODEL, WHISPER]);
let percent = 0;
setInterval(() => {
  percent = percent >= 100 ? 0 : percent + 4;
  engine.stepDownload(percent);
}, 120);

engine.onlyWritingFails = true;
engine.usdb = [
  { id: 1, artist: 'Band', title: 'Song', edition: 'SingStar', language: 'English', creator: 'somebody', year: '2004', golden_notes: true, views: 1234, url: '', score: 1 },
  { id: 2, artist: 'Band', title: 'Song (Live)', edition: '', language: 'English', creator: '', year: '', golden_notes: false, views: 56, url: '', score: 0.8 },
];

const [asked, setAsked] = createSignal('');
const audios = new Map<string, FakeAudio>();
const audioOf = (name: string): FakeAudio => {
  const audio = audios.get(name) ?? new FakeAudio({
    now: () => performance.now(), durationMs: SECONDS * 1000,
    peaks: source => madeUpPeaks(engine.songs[name]!, source === 'original' ? 0.2 : 0.01),
    pitches: (_, whole) => madeUpPitches(engine.songs[name]!, whole), voice: madeUpVoice(engine.songs[name]!),
  });
  if (!audios.has(name)) audio.mics.push({ id: 'right|USB mic', name: 'USB mic (right)', isDefault: false });
  audios.set(name, audio);
  return audio;
};
// A worker's timer isn't slowed down with the page
const ticks = new Worker(URL.createObjectURL(new Blob(['setInterval(() => postMessage(0), 50)'], { type: 'text/javascript' })));
ticks.onmessage = () => {
  for (const audio of audios.values()) audio.tick();
  const said = [...audios.values()].flatMap(audio => audio.calls.splice(0));
  if (said.length) setAsked(said.join(' · '));
};

const settings = memorySettings();
const video = new FakeVideoPreview(() => performance.now());
const videoPreview: FakeVideoPreview['start'] = (...args) => {
  setTimeout(() => video.loaded(), 1500);
  return video.start(...args);
};

function Demo() {
  const wanted = new URLSearchParams(location.search);
  document.documentElement.dataset['theme'] = wanted.get('theme') === 'light' ? 'light' : 'dark';
  document.documentElement.classList.toggle('desk', wanted.has('desk'));
  const [song, setSong] = createSignal(wanted.get('song') ?? 'note-types');
  const [language, setLanguage] = createSignal(wanted.get('language') ?? 'en');
  const [open, setOpen] = createSignal(true);
  const t: Translate = (key, ...args) =>
    (languages[`../languages/${language()}.json`]?.[key] ?? ofTheApp[`../../../languages/${language()}.json`]?.[key] ?? key)
      .replace(/\{(\d)\}/g, (placeholder, i) => String(args[i] ?? placeholder));
  const at = () => names.indexOf(song());
  const host: EditorHost = {
    close: () => setOpen(false), settings, videoPreview: { start: videoPreview },
    knownTags: async () => ['Christmas', 'Family', 'Road trip'],
    neighbours: () => ({ previous: at() > 0, next: at() < names.length - 1 }),
    openSong: direction => setSong(names[at() + (direction === 'next' ? 1 : -1)]!),
  };
  return (
    <>
      <div class="demo">
        <select value={song()} onChange={event => setSong(event.currentTarget.value)}>
          <For each={names}>{name => <option value={name}>{name}</option>}</For>
        </select>
        <select value={language()} onChange={event => setLanguage(event.currentTarget.value)}>
          <For each={Object.keys(languages)}>{path => <option value={path.slice(13, -5)}>{path.slice(13, -5)}</option>}</For>
        </select>
        <button
          type="button"
          onClick={() => {
            const { dataset } = document.documentElement;
            dataset['theme'] = dataset['theme'] === 'dark' ? 'light' : 'dark';
          }}
        >
          Dark or light
        </button>
        <button type="button" onClick={() => (engine.failure = engine.failure ? null : 'The disk is full')}>Let saving fail, or work again</button>
        <button type="button" onClick={forget}>Listening needs a download</button>
        <code class="muted">Asked of the sound: {asked()}</code>
      </div>
      <Show when={open()} fallback={<div class="closed"><button type="button" class="button" onClick={() => setOpen(true)}>Open the editor</button></div>}>
        <Editor session={song()} engine={engine} audio={audioOf(song())} host={host} t={t} language={language()} />
      </Show>
    </>
  );
}

Object.assign(globalThis, { engine, forget, audioOf, settings, video });
render(() => <Demo />, document.querySelector('#app')!);
