// The strip with the whole song, the zoom buttons, and what "/" plays.
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { beatToX, visibleBeats } from '@uk/editor-view';
import { settingKeys } from '../src/host.ts';
import { chart, open, pointAt, settle } from './helpers.ts';
import type { Opened } from './helpers.ts';

const LINES = [': 0 4 60 a', ': 10 10 62 b_', '- 25', ': 100 10 64 c', ': 130 10 64 d_', '- 150', ': 800 10 64 e_'];
const song = () => open(chart(...LINES));
// 60 s: beats -22 to 1180. The strip is 1202 pixels wide: a beat is a pixel
const WIDTH = 1202;
const seen = ({ session }: Opened) => {
  const { from, to } = visibleBeats(session.stage.view);
  return [Math.round(from), Math.round(to)];
};
const strip = ({ session }: Opened, ...xs: number[]) => {
  session.strip.down(xs[0]!, WIDTH);
  for (const x of xs.slice(1)) session.strip.move(x);
  session.strip.up();
};
const click = (o: Opened, beat: number, pitch: number) => {
  o.session.pointer.down(pointAt(o.session, beat, pitch));
  o.session.pointer.up(pointAt(o.session, beat, pitch));
};

describe('the strip with the whole song', () => {
  test('the window dragged scrolls and leaves the playhead', async () => {
    const o = await song();
    const [from, to] = seen(o);
    const { playheadMs } = o.session.playback;
    strip(o, from! + 22 + 25, from! + 22 + 325);
    assert.deepEqual([seen(o), o.session.playback.playheadMs], [[from! + 300, to! + 300], playheadMs]);
  });

  test('its edge dragged zooms; the zoom is kept with the song', async () => {
    const o = await song();
    const [from, to] = seen(o);
    strip(o, to! + 22, to! + 122);
    assert.deepEqual(seen(o), [from, to! + 100]);
    assert.equal(JSON.parse(o.settings.values.get(settingKeys.view('song'))!).zoom, o.session.stage.view.zoom);
  });

  test('a press beside it goes there, with the playhead, and can be dragged on', async () => {
    const o = await song();
    strip(o, 622);
    assert.deepEqual([seen(o), Math.round(o.session.playback.playheadMs)], [[575, 625], 31_000]);
    strip(o, 922, 1022);
    assert.deepEqual(seen(o), [975, 1025]);
  });

  test('Escape takes a drag back; while it is dragged the song does not turn the page', async () => {
    const o = await song();
    const before = seen(o);
    o.session.strip.down(before[0]! + 47, WIDTH);
    o.session.strip.move(500);
    o.key('Escape');
    o.session.strip.move(600);
    assert.deepEqual(seen(o), before);
    o.key('Space');
    o.session.strip.down(before[0]! + 47, WIDTH);
    o.session.strip.move(500);
    const there = seen(o);
    await o.pass(200);
    assert.deepEqual(seen(o), there);
  });
});

describe('zoom', () => {
  test('the whole song, and back to where it was, or to where the playhead was put meanwhile', async () => {
    const o = await song();
    o.session.strip.scroll(3);
    const before = o.session.stage.view;
    o.session.zoomWhole();
    assert.deepEqual([seen(o), o.session.zoomPlace], [[-22, 1180], 0]);
    o.session.zoomWhole();
    assert.deepEqual(o.session.stage.view, before, 'also with the playhead off the screen');
    o.session.zoomWhole();
    o.session.seek(40_000);
    o.session.zoomWhole();
    const x = beatToX(o.session.stage.view, 780);
    assert.ok(o.session.stage.view.zoom === before.zoom && x >= 0 && x <= 1000, `${x}`);
  });

  test('the whole song stays whole when the canvas gets another width', async () => {
    const o = await song();
    o.session.zoomWhole();
    o.session.resize(700, 600);
    assert.deepEqual(seen(o), [-22, 1180]);
    o.session.resize(1300, 600);
    assert.deepEqual(seen(o), [-22, 1180]);
  });

  test('this line: of the playhead, or of the selected note', async () => {
    const o = await song();
    o.session.seek(1000 + 105 * 50);
    o.session.zoomToLine();
    const ends = (from: number, to: number) => [from, to].map(beat => Math.round(beatToX(o.session.stage.view, beat)));
    assert.deepEqual(ends(100, 140), [32, 968]);
    o.session.strip.scroll(-Infinity);
    click(o, 15, 62);
    o.session.zoomToLine();
    assert.deepEqual(ends(0, 20), [32, 968]);
  });

  test('close up: the playhead in the middle', async () => {
    const o = await song();
    o.session.seek(20_000);
    o.session.zoomClose();
    assert.deepEqual([o.session.stage.view.zoom, Math.round(beatToX(o.session.stage.view, 380))], [40, 500]);
  });

  test('the slider leaves the playhead where it is on the screen', async () => {
    const o = await song();
    const x = beatToX(o.session.stage.view, o.session.playheadBeat);
    for (const place of [0.9, 0.7]) {
      o.session.setZoomPlace(place);
      assert.ok(Math.abs(o.session.zoomPlace - place) < 1e-9);
      assert.ok(Math.abs(beatToX(o.session.stage.view, o.session.playheadBeat) - x) < 1e-6);
    }
  });
});

/** Until the sound of `FakeAudio` begins after a start. */
const STARTS_MS = 100;

describe('playing around the selection', () => {
  const around = async () => {
    const o = await song();
    o.session.strip.scroll(-Infinity);
    click(o, 15, 62); // beats 10 to 20: 1.5 to 2 s
    o.session.seek(30_000);
    return o;
  };
  const at = (o: Opened) => Math.round(o.session.playback.playheadMs / 100) / 10;

  test('goes over the loop, which is back afterwards', async () => {
    const o = await around();
    o.session.change(editor => ({ ...editor, loop: { startBeat: 10, endBeat: 20 } }));
    o.key('/');
    assert.equal(o.audio.calls.filter(c => c.startsWith('loop')).at(-1), 'loop off');
    await o.pass(STARTS_MS + 1900);
    assert.deepEqual([o.session.state.playing, at(o)], [true, 2.4]);
    await o.pass(900);
    assert.deepEqual([o.session.state.playing, at(o), o.audio.calls.filter(c => c.startsWith('loop')).at(-1)], [false, 30, 'loop 1500-2000']);
  });

  test('again it begins anew and still knows the way back; Space stays where it is', async () => {
    const o = await around();
    o.key('/');
    await o.pass(1000);
    o.key('/');
    await o.pass(STARTS_MS + 500);
    assert.equal(at(o), 1);
    await o.pass(2400);
    assert.deepEqual([o.session.state.playing, at(o)], [false, 30]);
    o.key('/');
    await o.pass(1000);
    o.key('Space');
    await o.pass(3000);
    assert.equal(o.session.state.playing, false);
    assert.ok(at(o) >= 1.4 && at(o) <= 1.8, `${at(o)}`);
  });

  test('a jump meanwhile plays on from there', async () => {
    const o = await around();
    o.key('/');
    await o.pass(500);
    o.session.seek(10_000);
    await o.pass(STARTS_MS + 3000);
    assert.deepEqual([o.session.state.playing, at(o)], [true, 13]);
  });

  test('without drawing it ends too', async () => {
    const o = await around();
    o.key('/');
    for (let i = 0; i < 80; i++) {
      o.wait(50);
      o.audio.tick();
      await settle();
    }
    assert.equal(o.audio.calls.filter(c => c === 'pause').length, 1);
  });
});
