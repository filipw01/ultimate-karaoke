/** The bar over the game, the Game Player card, the bar of the sync test, the Audio Input, Audio Output or Songbook panel, with a stage whose time only goes on when the test says so. */
import { render } from '@solidjs/web';
import { Show, createSignal } from 'solid-js';
import { DUET, FakeStage, SONG } from '../../demo/fake-stage.ts';
import { FakeSongbook } from '../../demo/fake-songbook.ts';
import { FakeDesk } from '../../demo/fakes.ts';
import { fill } from '../../demo/texts.ts';
import type { GamePlayerHost } from '../../src/player-host.ts';
import type { Page, TextKey } from '../../src/texts.ts';
import { AudioInput } from '../../src/ui/audio-input.tsx';
import { AudioOutput } from '../../src/ui/audio-output.tsx';
import { GameBar } from '../../src/ui/game-bar.tsx';
import { GamePlayer } from '../../src/ui/game-player.tsx';
import { Songbook } from '../../src/ui/songbook.tsx';
import { SyncTestBar } from '../../src/ui/sync-test-bar.tsx';

declare global {
  var TEXTS: Readonly<Record<TextKey, string>>;
  var ready: boolean;
  var test: unknown;
}

let now = 0;
const said: string[] = [];
const page: Page = { t: (key, ...args) => fill(TEXTS[key], args, 'en'), tip: text => text, failed: error => said.push(String(error)) };
const desk = new FakeDesk(() => Promise.resolve());
const stage = new FakeStage(() => now, desk);
const [view, setView] = createSignal(stage.view);
stage.onView(next => setView(() => next));
const [audio, setAudio] = createSignal(desk.view);
desk.onView(next => setAudio(() => next));

let listening = 0;
const host: GamePlayerHost = Object.assign(Object.create(stage) as FakeStage, {
  onLevels: (listener: Parameters<GamePlayerHost['onLevels']>[0]) => {
    listening++;
    const stop = stage.onLevels(listener);
    return () => {
      listening--;
      stop();
    };
  },
});
/** In a box as that of the app's layer. */
const bar = () => (
  <div style={{ position: 'absolute', top: '24px', left: '50%', transform: 'translateX(-50%)' }}>
    <GameBar page={page} view={view()} volume={audio().output.game.gain} host={host} backToDj={() => said.push('back to the DJ')} />
  </div>
);
const card = () => (
  <GamePlayer
    page={page} view={view()} players={audio().input.players} volume={audio().output.game.gain} host={host}
    window={{ assignVoices() {}, close() {}, place: { x: 20, y: 20 }, moved() {} }}
  />
);

const input = () => <AudioInput page={page} view={audio()} host={desk} />;
const output = () => <AudioOutput page={page} view={audio().output} host={desk} />;

const sync = () => <Show when={audio().output.syncTestRuns}><SyncTestBar page={page} view={audio().output} host={desk} /></Show>;

const book = new FakeSongbook(() => Promise.resolve());
const [guests, setGuests] = createSignal(book.view);
book.onView(next => setGuests(() => next));
const songbook = () => <Songbook page={page} view={guests()} host={book} />;

let takeAway = () => {};
globalThis.test = {
  stage, desk, book, SONG, DUET,
  get listening() { return listening; },
  show(what: 'bar' | 'card' | 'input' | 'output' | 'sync' | 'songbook' | null) {
    takeAway();
    takeAway = what ? render({ bar, card, input, output, sync, songbook }[what], document.getElementById('app')!) : () => {};
  },
  /** Time goes by, a little at a time as in the app. */
  pass(seconds: number) {
    for (let i = 0; i < seconds * 10; i++) {
      now += 100;
      stage.tick();
    }
  },
  /** What was called since the last time, also what went wrong. */
  calls: () => [...stage.calls.splice(0), ...desk.calls.splice(0), ...book.calls.splice(0), ...said.splice(0)],
};
globalThis.ready = true;
