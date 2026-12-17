import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { FakeDesk } from '../demo/fakes.ts';
import { FakePreview } from '../demo/fake-preview.ts';
import { djMicSwitchTip, previewTimes } from '../src/preview.ts';

const SONG = { title: 'All Five Kinds', artist: 'The Fixtures' };

function player() {
  const clock = { ms: 5000 };
  const desk = new FakeDesk(() => Promise.resolve());
  const preview = new FakePreview(() => clock.ms, desk);
  return { clock, desk, preview, times: () => previewTimes(preview.view, preview.nowSec()) };
}

test('as the core has it: the same fields in the same order, with the app\'s around them', () => {
  const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
  const there = [.../pub struct PreviewView \{([^}]*)\}/.exec(read('../../../crates/uk-app/src/playback/preview.rs'))![1]!.matchAll(/^ {4}pub (\w+):/gm)]
    .map(m => m[1]!.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase()));
  const here = [.../interface PreviewView \{([\s\S]*?)\n\}/.exec(read('../src/preview-host.ts'))![1]!.matchAll(/^ {2}readonly (\w+):/gm)].map(m => m[1]);
  assert.deepEqual(here, ['song', ...there.slice(1), 'picture', 'showsVideo', 'canLoad']);
  assert.equal(there[0], 'songId');
});

describe('where the preview is', () => {
  test('goes on by itself while it plays, to the end and not further', () => {
    const { clock, preview, times } = player();
    assert.equal(times(), null);
    preview.load(SONG, null);
    assert.equal(times(), null, 'its length is not known yet');
    preview.loaded(200);
    clock.ms += 50_000;
    assert.deepEqual(times(), { elapsed: '0:50', remaining: '2:30', fraction: 0.25 });
    void preview.toggle();
    clock.ms += 10_000;
    assert.equal(times()?.elapsed, '0:50');
    void preview.toggle();
    clock.ms += 500_000;
    assert.deepEqual(times(), { elapsed: '3:20', remaining: '0:00', fraction: 1 });
  });

  test('also back', async () => {
    const { clock, preview, times } = player();
    preview.load(SONG, null);
    preview.loaded(200);
    clock.ms += 100_000;
    await preview.seek(20);
    assert.equal(times()?.elapsed, '0:20');
  });

  test('a load that was stopped leaves it empty', async () => {
    const { preview, times } = player();
    preview.load(SONG, null);
    await preview.cancelLoad();
    preview.loaded();
    assert.deepEqual([preview.view.song, preview.view.isLoading, times()], [null, false, null]);
  });
});

test('what the switch of the DJ\'s microphone says', () => {
  const { djMic } = player().desk.view;
  const tip = (change: Partial<typeof djMic>) => djMicSwitchTip({ ...djMic, mic: { deviceId: 'USB Mic', side: 'Mono' }, canTurnOn: true, ...change });
  assert.deepEqual([tip({}), tip({ on: true }), tip({ connecting: true }), tip({ canTurnOn: false }), tip({ canTurnOn: false, on: true })],
    ['dj_mic.switch_on_tip', 'dj_mic.switch_off_tip', 'dj_mic.connecting', 'dj_mic.off_during_song', 'dj_mic.switch_off_tip']);
});
