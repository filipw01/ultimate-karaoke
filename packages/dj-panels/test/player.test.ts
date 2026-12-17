import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import type { GamePlayerView, StagePosition } from '../src/player-host.ts';
import { LYRICS_HIDING } from '../src/player-host.ts';
import { buttonsOf, clockAt, clockText, firstPlace, insideWindow, playTip, skipTarget, speedText, timesAt, voiceText } from '../src/player.ts';
import { DUET, FakeStage, SONG } from '../demo/fake-stage.ts';
import en from '../languages/en.json' with { type: 'json' };
import type { Translate } from '../src/texts.ts';

const t: Translate = (key, ...args) => en[key].replace(/\{(\d)\}/g, (_, i) => String(args[i]));
const desk = { setVolume: async () => {}, setMixGain: async () => {}, setMixMuted: async () => {} };

function stageAt() {
  const clock = { ms: 10_000 };
  const stage = new FakeStage(() => clock.ms, desk);
  const pass = (sec: number) => {
    for (let left = sec * 1000; left > 0; left -= 50) {
      clock.ms += Math.min(50, left);
      stage.tick();
    }
  };
  return { stage, pass };
}

describe('time', () => {
  const position: StagePosition = { atCoreSec: 100, clockSec: 40, running: true, timeline: { startSec: 10, endSec: 210 } };

  test('goes on between two views, with the speed', () => {
    assert.equal(clockAt(position, 1, 102), 42);
    assert.equal(clockAt(position, 0.8, 110), 48);
    assert.equal(clockAt({ ...position, running: false }, 1, 110), 40);
    assert.equal(clockAt(position, 1, 99), 40, 'never back');
  });

  test('elapsed, remaining, fraction: as SongTimeline', () => {
    assert.deepEqual(timesAt(position, 1, 100), { elapsed: '0:30', remaining: '2:50', fraction: 0.15 });
    assert.deepEqual(timesAt(position, 1, 1000), { elapsed: '3:20', remaining: '0:00', fraction: 1 });
    assert.equal(timesAt({ ...position, clockSec: 0, running: false }, 1, 0).elapsed, '0:00');
    assert.equal(timesAt({ ...position, timeline: { startSec: 5, endSec: 5 } }, 1, 100).fraction, 0);
    assert.equal(clockText(605.9), '10:05');
  });

  test('skipping goes forward only', () => {
    assert.equal(skipTarget(position, 1, 100, 0.5), 110);
    assert.equal(skipTarget(position, 1, 100, 0.1), null);
    assert.equal(skipTarget(position, 1, 100, 0.151), null, 'a press on the knob');
    const rust = readFileSync(new URL('../../../crates/uk-core/src/playback/playback_rules.rs', import.meta.url), 'utf8');
    assert.match(rust, /MIN_SKIP_SEC: f64 = 1\.0;/);
  });
});

describe('the words on the card', () => {
  test('speed', () => assert.deepEqual([1, 0.9, 0.75, 1.5, 0.7000001].map(speedText), ['1×', '0.9×', '0.75×', '1.5×', '0.7×']));

  test('voices: the file\'s name, else a number', () => {
    const singer = (voice: 0 | 1 | -1 | null) => ({ playerId: 1, display: 1 as const, voice });
    assert.deepEqual([0, 1, -1, null].map(voice => voiceText(t, singer(voice as 0), DUET)), ['Bradley Cooper', 'Voice 2', 'Both voices', '']);
  });

  test('lyrics hiding has the core\'s steps', () => {
    const rust = readFileSync(new URL('../../../crates/uk-core/src/game/lyrics_hiding.rs', import.meta.url), 'utf8');
    const body = rust.slice(rust.indexOf('pub enum LyricsHiding {'));
    assert.deepEqual([...body.slice(0, body.indexOf('\n}')).matchAll(/^ {4}(\w+)(?: = \d+)?,/gm)].map(m => m[1]), [...LYRICS_HIDING]);
  });
});

describe('the buttons', () => {
  const shown = (view: GamePlayerView) => Object.entries(buttonsOf(view)).filter(([, is]) => is).map(([name]) => name).join(' ');

  test('without a display there is one', () => {
    const { stage } = stageAt();
    stage.load(SONG);
    stage.loaded();
    assert.equal(shown(stage.view), 'homeAndReady play stopAndSkip speed');
    stage.displaysOpen = false;
    stage.tell();
    assert.equal(shown(stage.view), 'selectDisplays');
  });

  test('on one screen: play, and stop only during a song', async () => {
    const { stage, pass } = stageAt();
    stage.isSingleScreen = true;
    stage.load(SONG);
    stage.loaded();
    assert.equal(shown(stage.view), 'play speed');
    await stage.play();
    pass(4);
    assert.equal(shown(stage.view), 'play stopAndSkip speed');
  });

  test('a whole round', async () => {
    const { stage, pass } = stageAt();
    const seen: string[] = [];
    stage.onView(view => void (seen.at(-1) !== `${view.state}${view.countdown || ''}` && seen.push(`${view.state}${view.countdown || ''}`)));
    stage.load(SONG);
    assert.deepEqual([stage.view.song, stage.view.loading?.title], [null, SONG.title]);
    stage.loaded();
    await stage.getReady();
    await stage.play();
    assert.equal(playTip(stage.view), 'game_player.starting');
    pass(5);
    assert.ok(stage.view.canSkipToLyrics);
    await stage.skipToLyrics();
    pass(0.1);
    assert.equal(stage.view.canSkipToLyrics, false);
    await stage.pause();
    assert.equal(playTip(stage.view), 'game_player.resume');
    await stage.resume();
    assert.equal(playTip(stage.view), 'game_player.pause');
    pass(90);
    assert.equal(playTip(stage.view), 'game_player.play_again');
    assert.deepEqual(seen, ['Idle', 'Loaded', 'Preview', 'Countdown3', 'Countdown2', 'Countdown1', 'Playing', 'Paused', 'Playing', 'Score']);
  });
});

describe('where the card is', () => {
  const card = { width: 420, height: 500 };

  test('first beside the right panel', () => assert.deepEqual(firstPlace(card, { width: 1440, height: 860 }, 340), { x: 664, y: 16 }));

  test('always inside the window, at least its header', () => {
    assert.deepEqual(insideWindow({ x: 2000, y: -30 }, card, { width: 1440, height: 860 }), { x: 1020, y: 0 });
    assert.deepEqual(insideWindow({ x: 300, y: 300 }, card, { width: 400, height: 400 }), { x: 0, y: 0 });
  });
});
