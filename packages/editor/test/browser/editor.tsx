/** The editor with one small song, as the demo without its buttons. */
import { render } from '@solidjs/web';
import { FakeAudio, FakeEngine, FakeVideoPreview, memorySettings, songOf } from '../../demo/fakes.ts';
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

const show = (withPreview: boolean) => render(() => (
  <Editor
    session="song" engine={engine} audio={audio} language="en" t={(key, ...args) => TEXTS[key].replace(/\{(\d)\}/g, (placeholder, i) => String(args[i] ?? placeholder))}
    host={{ close() {}, settings: memorySettings(), ...(withPreview && { videoPreview: video }) }}
  />
), document.getElementById('app')!);

let takeAway = () => {};
globalThis.test = {
  video, audio,
  show(withPreview: boolean) {
    takeAway();
    takeAway = show(withPreview);
  },
  pass: (seconds: number) => void (now += seconds * 1000),
};
globalThis.ready = true;
