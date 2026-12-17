import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { PlaybackMessage } from '../src/audio.ts';
import { coreAudio } from '../src/core-audio.ts';
import type { CoreMessage } from '../src/core-audio.ts';
import { settle } from './helpers.ts';

/** A core whose clock began 5000 ms after the page's; each answer waits until it is let go, unless `quick`. */
function fakeCore({ quick = true, answers = {} as Record<string, unknown> } = {}) {
  let now = 10_000;
  const calls: unknown[] = [];
  const waiting: (() => void)[] = [];
  let tell: (message: CoreMessage) => void = () => {};
  const audio = coreAudio({
    channel: listener => (tell = listener, 'channel'),
    invoke: async <T>(command: string, args?: Record<string, unknown>): Promise<T> => {
      if (command === 'core_now_ms') {
        // The way there and back takes 1 to 9 ms, not the same both ways; only the quickest is even
        const pings = calls.filter(c => c === command).length;
        const [there, back] = pings === 7 ? [0.5, 0.5] : [2, pings % 8];
        now += there;
        const core = now - 5000;
        now += back;
        calls.push(command);
        return core as T;
      }
      calls.push(args ? [command, args] : command);
      if (!quick) await new Promise<void>(done => waiting.push(done));
      if (answers[command] instanceof Error) throw answers[command];
      return answers[command] as T;
    },
  }, () => now);
  return { audio, calls, waiting, tell: (message: CoreMessage) => tell(message), seen: () => calls.filter(c => c !== 'core_now_ms') };
}

const floats = (...values: number[]): ArrayBuffer => new Float32Array(values).buffer;

test('opening listens first and compares the clocks; the messages come in the page\'s time', async () => {
  const core = fakeCore({ answers: { editor_open: { durationMs: 1234 } } });
  const heard: PlaybackMessage[] = [];
  const end = core.audio.onMessage(message => heard.push(message));
  const addresses = { vocals: 'http://engine/v' };
  assert.deepEqual(await core.audio.open({ sessionId: 'a', addresses }), { durationMs: 1234 });
  assert.deepEqual(core.seen(), [['editor_listen', { channel: 'channel' }], ['editor_open', { addresses }]]);
  assert.equal(core.calls.filter(c => c === 'core_now_ms').length, 20);

  const message = { playing: true, positionMs: 500, speed: 1, loop: null, jump: 1 };
  core.tell({ type: 'playback', atMs: 100, jumpAtMs: 90, ...message });
  assert.deepEqual(heard, [{ atMs: 5100, jumpAtMs: 5090, ...message }]);
  end();
  core.tell({ type: 'playback', atMs: 100, jumpAtMs: 90, ...message });
  assert.equal(heard.length, 1);
  await core.audio.open({ sessionId: 'b', addresses });
  assert.equal(core.seen().filter(c => Array.isArray(c) && c[0] === 'editor_listen').length, 1);
});

test('the commands go one after the other, also after one that was refused; slow ones hold nobody up', async () => {
  const core = fakeCore({ quick: false });
  const { audio } = core;
  const all = [audio.seek(100), audio.play(), audio.scrub(null), audio.tone(60), audio.tone(null), audio.setLoop(null), audio.setSpeed(0.25)];
  void audio.peaks('vocals').catch(() => {});
  await settle();
  assert.deepEqual(core.seen(), [['editor_peaks', { source: 'vocals' }], ['editor_send', { command: { type: 'seek', ms: 100 } }]]);
  while (core.waiting.length) {
    core.waiting.shift()!();
    await settle();
  }
  await Promise.all(all);
  assert.deepEqual(core.seen().slice(2).map(c => (c as [string, { command: object }])[1].command), [
    { type: 'play' }, { type: 'scrub', ms: null }, { type: 'tone', pitch: 60, lengthMs: null }, { type: 'tone', pitch: null, lengthMs: null },
    { type: 'loop', loop: null }, { type: 'speed', speed: 0.25 },
  ]);

  const refusing = fakeCore({ answers: { editor_send: new Error('no device') } });
  await assert.rejects(refusing.audio.play(), /no device/);
  await assert.rejects(refusing.audio.pause(), /no device/);
  assert.equal(refusing.seen().length, 2);
});

test('closing waits for the opening', async () => {
  const core = fakeCore({ answers: { editor_open: new Error('gone') } });
  const opening = core.audio.open({ sessionId: 'a', addresses: {} });
  const closing = core.audio.close();
  await assert.rejects(opening, /gone/);
  await closing;
  assert.equal(core.seen().at(-1), 'editor_close');
});

test('rows of numbers and the recording come as bytes', async () => {
  const { audio } = fakeCore({ answers: {
    editor_peaks: floats(750, 0.25, 0.5), editor_pitch_line: floats(12, 100, 112, 60, 60.5), editor_vocal_trace: floats(25),
    editor_record: floats(1),
  } });
  assert.deepEqual(await audio.peaks('vocals'), { perSecond: 750, values: new Float32Array([0.25, 0.5]) });
  assert.deepEqual(await audio.pitchLine('vocals'), {
    stepMs: 12, timesMs: new Float32Array([100, 112]), pitches: new Float32Array([60, 60.5]),
  });
  assert.equal((await audio.vocalTrace('vocals')).timesMs.length, 0);
  const take = await audio.record({ startMs: 0, endMs: 10 }, 3000, 1);
  assert.deepEqual([take?.type, take?.size], ['audio/wav', 4]);
  assert.equal(await fakeCore({ answers: { editor_record: new ArrayBuffer(0) } }).audio.record({ startMs: 0, endMs: 10 }, 0, 1), null);
});

test('the microphone\'s messages go to their own listeners', async () => {
  const core = fakeCore();
  const heard: unknown[] = [];
  core.audio.onMicrophone(message => heard.push(message));
  await core.audio.openMicrophone('usb:left', 1.5);
  const message = { level: 0.2, overloaded: false, note: 60, pitch: 60.2, songMs: 900, lost: false };
  core.tell({ type: 'microphone', ...message });
  assert.deepEqual(heard, [message]);
  assert.deepEqual(core.seen(), [['editor_listen', { channel: 'channel' }], ['editor_open_microphone', { id: 'usb:left', gain: 1.5 }]]);
});

test('a recording is asked for with its lead-in and speed, and the take can be heard', async () => {
  const core = fakeCore({ answers: { editor_record: floats(1) } });
  const passage = { startMs: 100, endMs: 2100 };
  await core.audio.record(passage, 4000, 0.5);
  await core.audio.playTake(true);
  await core.audio.stopRecording({ keep: false });
  assert.deepEqual(core.seen(), [
    ['editor_record', { passage, leadInMs: 4000, speed: 0.5 }], ['editor_play_take', { play: true }], ['editor_stop_recording', { keep: false }],
  ]);
});
