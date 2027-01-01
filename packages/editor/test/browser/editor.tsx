/** The editor with one small song, as the demo without its buttons. */
import { render } from '@solidjs/web';
import { WAVEFORM, WORKSHOP_SIZES, notesBottom, notesTop, waveTop } from '@uk/editor-view';
import type { Viewport } from '@uk/editor-view';
import { FOLDED_PX, belowVocals, musicHeight } from '../../src/tracks.ts';
import type { MixSource } from '../../src/audio.ts';
import { settingKeys } from '../../src/host.ts';
import { FakeAudio, FakeEngine, FakeVideoPreview, draftWith, madeUpPeaks, madeUpVoice, memorySettings, songOf } from '../../demo/fakes.ts';
import type { TextKey } from '../../src/texts.ts';
import { Editor } from '../../src/ui/editor.tsx';

declare global {
  var TEXTS: Readonly<Record<TextKey, string>>;
  var ready: boolean;
  var test: unknown;
}

const text = '#TITLE:Song\n#ARTIST:Band\n#BPM:300\n#GAP:1000\n: 0 4 60 Hel\n: 4 4 62 lo\nE';
const engine = new FakeEngine({ song: songOf(text, 60) });
const audio = new FakeAudio({ now: () => performance.now(), durationMs: 60_000 });
let now = 0;
const video = new FakeVideoPreview(() => now);
setInterval(() => audio.tick(), 50);

// As high as the window, as an app shows it
document.getElementById('app')!.style.height = '100vh';

let takeAway = () => {};

interface Options {
  panels?: object;
  /** What the engine says of the song's sounds, and what it can't give. */
  sources?: object; missing?: MixSource[];
  /** With songs around it, several microphones, and everything an app can do. */
  app?: boolean;
  sing?: boolean; doubts?: boolean; duet?: boolean; edited?: boolean; headers?: string;
}

let heard = audio;
/** A longer song with what a test needs. */
const open = ({ panels, sources = {}, missing = [], app = false, sing = false, doubts = false, duet = false, edited = false, headers = '' }: Options) => {
  const words = ['Lan', 'terns ', 'on ', 'the ', 'wa', 'ter '];
  const line = (at: number) => words.map((word, i) => `: ${at + i * 6} 5 ${60 + (i * 5) % 9} ${word}`).join('\n');
  const lines = [0, 50, 100, 150, 200].map(line).join('\n- 46\n').replace(/- 46/g, '');
  const voices = duet ? `P1\n${lines}\nP2\n${lines.replaceAll(' 5 ', ' 4 ')}` : lines;
  const song = songOf(`#TITLE:Made-up Song\n#ARTIST:The Nobodies\n#TAGS:Draft\n#BPM:300\n#GAP:1000\n${duet ? '#P1:Ann\n#P2:Ben\n' : ''}${headers}${voices}\nE`.replace(/\n\n+/g, '\n'), 60);
  if (edited) song.edited = [];
  const engine = new FakeEngine({ song });
  engine.sources = sources;
  if (doubts) engine.queued = draftWith({ low_confidence: { syllables: 5, share: 0.1, lines: [{ line: 2, start_ms: 3500, syllables: 4, low: 3, confidence: 0.08 }] } });
  heard = new FakeAudio({
    now: () => performance.now(), durationMs: 60_000, ...(sing && { voice: madeUpVoice(song) }),
    peaks: source => madeUpPeaks(song, source === 'instrumental' ? 0.3 : source === 'original' ? 0.2 : 0.01),
  });
  heard.missing = missing;
  if (app) heard.mics.push({ id: 'right|USB mic', name: 'USB mic (right)', isDefault: false });
  const settings = memorySettings();
  if (panels) settings.values.set(settingKeys.panels, JSON.stringify(panels));
  const text = (key: TextKey, ...args: (string | number)[]) => (TEXTS[key] ?? key).replace(/\{(\d)\}/g, (placeholder, i) => String(args[i] ?? placeholder));
  takeAway();
  takeAway = render(() => (
    <Editor
      session="song" engine={engine} audio={heard} language="en" t={text}
      host={{ close() {}, settings, ...(app && { processAgain() {}, openSong() {}, neighbours: () => ({ previous: true, next: true }) }) }}
    />
  ), document.getElementById('app')!);
};
setInterval(() => heard !== audio && heard.tick(), 50);

const show = (withPreview: boolean) => render(() => (
  <Editor
    session="song" engine={engine} audio={audio} language="en" t={(key, ...args) => TEXTS[key].replace(/\{(\d)\}/g, (placeholder, i) => String(args[i] ?? placeholder))}
    host={{ close() {}, settings: memorySettings(), ...(withPreview && { videoPreview: video }) }}
  />
), document.getElementById('app')!);

globalThis.test = {
  video, open,
  get audio() { return heard; },
  /** Where the canvas has the tracks, from its top. */
  tracks(vocalsShown: boolean, musicShown: boolean) {
    const waveform = vocalsShown ? WAVEFORM.start : 0;
    const { height } = document.querySelector('.uke-roll canvas')!.getBoundingClientRect();
    const sounds = { has: new Set(['original', 'vocals'] as const), hasMusic: true, vocalSource: 'vocals' } as const;
    const view: Viewport = { width: 0, height, scrollX: 0, zoom: 1, waveform, below: belowVocals(sounds, { waveform, musicShown }), pitches: { min: 0, max: 1 }, sizes: WORKSHOP_SIZES };
    return { notesTop: notesTop(view), notesBottom: notesBottom(view), waveTop: waveTop(view), musicTop: height - musicHeight(musicShown), vocals: waveform || FOLDED_PX };
  },
  show(withPreview: boolean) {
    takeAway();
    takeAway = show(withPreview);
  },
  pass: (seconds: number) => void (now += seconds * 1000),
};
globalThis.ready = true;
