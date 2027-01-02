/** The editor with a duet of four minutes and all its sound, to look at and to measure how long a frame takes. */
import { render } from '@solidjs/web';
import { FakeAudio, FakeEngine, madeUpPeaks, madeUpPitches, memorySettings, songOf } from '../../demo/fakes.ts';
import type { TextKey } from '../../src/texts.ts';
import { Editor } from '../../src/ui/editor.tsx';

declare global {
  var TEXTS: Readonly<Record<TextKey, string>>;
  var ready: boolean;
  var test: unknown;
}

const SECONDS = 240;
/** Every line: 32 beats with five notes, and a pause. At 300 BPM a beat is 50 ms. */
const singer = (from: number, pitch: number) => Array.from({ length: 58 }, (_, line) => {
  const start = from + line * 80;
  const notes = Array.from({ length: 5 }, (_, i) => `${i === 4 ? '*' : ':'} ${start + i * 7} 6 ${pitch + ((line * 3 + i * 2) % 9)} la${i === 4 ? '_' : ''}`);
  return [...notes, `- ${start + 36}`];
}).flat().join('\n');
const text = `#TITLE:Song\n#ARTIST:Band\n#BPM:300\n#GAP:1000\nP1\n${singer(0, 60)}\nP2\n${singer(40, 52)}\nE`;
const song = songOf(text, SECONDS);
const engine = new FakeEngine({ song });
const audio = new FakeAudio({
  now: () => performance.now(), durationMs: SECONDS * 1000, peaks: source => madeUpPeaks(song, source === 'original' ? 0.2 : 0.01), pitches: (_, whole) => madeUpPitches(song, whole),
});
setInterval(() => audio.tick(), 50);

/** How long each frame's work took, and when it began. */
const frames: { at: number; ms: number }[] = [];
const ask = globalThis.requestAnimationFrame.bind(globalThis);
globalThis.requestAnimationFrame = work => ask(at => {
  const begun = performance.now();
  work(at);
  frames.push({ at, ms: performance.now() - begun });
});

// As the app has it: the whole window
document.body.style.margin = '0';
Object.assign(document.getElementById('app')!.style, { height: '100vh', display: 'grid' });
render(() => (
  <Editor
    session="song" engine={engine} audio={audio} language="en" t={(key, ...args) => TEXTS[key].replace(/\{(\d)\}/g, (placeholder, i) => String(args[i] ?? placeholder))}
    host={{ close() {}, settings: memorySettings() }}
  />
), document.getElementById('app')!);
globalThis.test = { audio, frames };
globalThis.ready = true;
