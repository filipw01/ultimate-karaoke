/** The editor with a longer song, or a duet, for what stands beside the roll. */
import { render } from '@solidjs/web';
import { beatToX, pitchToY } from '@uk/editor-view';
import { FakeAudio, FakeEngine, memorySettings, songOf } from '../../demo/fakes.ts';
import { Session } from '../../src/session.ts';
import type { TextKey } from '../../src/texts.ts';
import { Editor } from '../../src/ui/editor.tsx';

declare global {
  var TEXTS: Readonly<Record<TextKey, string>>;
  var ready: boolean;
  var test: unknown;
}

const LINES = 40;
/** Every 40 beats, so every 2 s, a line of four syllables; `from`: the beat of the first. */
const lines = (from: number, word: string) => Array.from({ length: LINES }, (_, i) =>
  [0, 1, 2, 3].map(k => `: ${from + i * 40 + k * 6} 5 ${60 + k} ${k % 2 ? 'la ' : word}`).join('\n')).map((line, i) => `${line}\n- ${from + i * 40 + 30}`).join('\n');
const head = '#TITLE:Song\n#ARTIST:Band\n#BPM:300\n#GAP:1000\n';
const songs = {
  song: songOf(`${head}${lines(0, 'do')}\nE`, 90),
  duet: songOf(`${head}#P1:Ann\n#P2:Ben\nP1\n${lines(0, 'do')}\nP2\n${lines(10, 're')}\nE`, 90),
};
const engine = new FakeEngine(songs);
const audio = new FakeAudio({ now: () => performance.now(), durationMs: 90_000 });
setInterval(() => audio.tick(), 50);

/** The open one, to compare what is shown with where its playhead is. */
let session: Session | undefined;
const { frame } = Session.prototype;
Session.prototype.frame = function (this: Session) {
  session = this;
  frame.call(this);
};

const videos: string[] = [];
let takeAway = () => {};
globalThis.test = {
  audio, engine, songs, videos,
  get session() {
    return session;
  },
  /** The middle of a note, on the roll. */
  pointOf: ({ startBeat, duration, pitch }: { startBeat: number; duration: number; pitch: number }) =>
    ({ x: beatToX(session!.stage.view, startBeat + duration / 2), y: pitchToY(session!.stage.view, pitch) }),
  addVideo(base64: string) {
    videos.push(URL.createObjectURL(new Blob([Uint8Array.from(atob(base64), letter => letter.charCodeAt(0))], { type: 'video/webm' })));
  },
  async show(session: keyof typeof songs, panels = { preview: true, inspector: true }) {
    takeAway();
    const settings = memorySettings();
    await settings.write('editor.panels', JSON.stringify(panels));
    takeAway = render(() => (
      <Editor
        session={session} engine={engine} audio={audio} language="en"
        t={(key, ...args) => (TEXTS[key] ?? key).replace(/\{(\d)\}/g, (placeholder, i) => String(args[i] ?? placeholder))}
        host={{ close() {}, settings, songVideo: () => videos }}
      />
    ), document.getElementById('app')!);
  },
};
document.getElementById('app')!.style.cssText = 'height:100vh;display:grid';
document.body.style.margin = '0';
globalThis.ready = true;
