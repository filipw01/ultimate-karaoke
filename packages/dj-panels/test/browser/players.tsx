/** The bar over the game, the Game Player card, the bar of the sync test, the Audio Input or the Game Displays panel, with a stage whose time only goes on when the test says so. */
import { render } from '@solidjs/web';
import { Show, createSignal } from 'solid-js';
import { DUET, FakeStage, SONG } from '../../demo/fake-stage.ts';
import { FakeDesk, FakeDisplays } from '../../demo/fakes.ts';
import { fill } from '../../demo/texts.ts';
import type { GamePlayerHost } from '../../src/player-host.ts';
import type { Page, TextKey } from '../../src/texts.ts';
import { AudioInput } from '../../src/ui/audio-input.tsx';
import { GameBar } from '../../src/ui/game-bar.tsx';
import { GameDisplays } from '../../src/ui/game-displays.tsx';
import { GamePlayer } from '../../src/ui/game-player.tsx';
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
stage.isSingleScreen = true;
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
    window={{ openDisplays() {}, assignVoices() {}, close() {}, place: { x: 20, y: 20 }, moved() {} }}
  />
);

const input = () => <AudioInput page={page} view={audio()} host={desk} />;

const sync = () => <Show when={audio().output.syncTestRuns}><SyncTestBar page={page} view={audio().output} host={desk} /></Show>;

const screens = new FakeDisplays();
const [effects, setEffects] = createSignal({ stuttered: false, reduced: false });
const displays = () => (
  <GameDisplays
    page={page} view={screens.view} players={audio().input.players} host={screens}
    effects={{
      ...effects(),
      setReduced: async reduced => {
        said.push(`setReduced ${reduced}`);
        setEffects(now => ({ ...now, reduced }));
      },
    }}
  />
);

let takeAway = () => {};
globalThis.test = {
  stage, desk, SONG, DUET, setEffects,
  get listening() { return listening; },
  show(what: 'bar' | 'card' | 'input' | 'displays' | 'sync' | null) {
    takeAway();
    takeAway = what ? render({ bar, card, input, displays, sync }[what], document.getElementById('app')!) : () => {};
  },
  /** Time goes by, a little at a time as in the app. */
  pass(seconds: number) {
    for (let i = 0; i < seconds * 10; i++) {
      now += 100;
      stage.tick();
    }
  },
  /** What was called since the last time, also what went wrong. */
  calls: () => [...stage.calls.splice(0), ...desk.calls.splice(0), ...said.splice(0)],
};
globalThis.ready = true;
