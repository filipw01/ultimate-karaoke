/** Singing along and the singer's voice. The microphone's messages come from `sung.json`: what the app's own pitch detection heard in a
 * made-up voice (`voice/`), so each run is the same. */
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { DEFAULT_THEME, arrange, sungBlocks } from '@uk/editor-view';
import type { VoiceSample } from '../demo/fakes.ts';
import { settingKeys } from '../src/host.ts';
import { SungTrack, readVoices } from '../src/voices.ts';
import type { trailFile } from '../src/trail.ts';
import type { Tolerance } from '../src/voices.ts';
import { LINES, chart, open, pointAt, settle } from './helpers.ts';
import type { Opened } from './helpers.ts';
import recorded from './sung.json' with { type: 'json' };

const voice = recorded.samples as unknown as readonly VoiceSample[];
const SONG = chart(...recorded.chart);
const openToSing = (prepare: Parameters<typeof open>[1] = () => {}) => open(SONG, prepare, { voice });

/** Each note with how much of it the trail covers, in percent. */
function marks({ session }: Opened, tolerance: Tolerance): Record<string, number> {
  const { editor } = session.state;
  const { gapMs } = editor.chart;
  const blocks = [...sungBlocks(editor, arrange(editor).sung, session.voices.sung, { tolerance, between: true })];
  return Object.fromEntries(arrange(editor).sung.map(note => {
    const [from, to] = [gapMs + note.startBeat * 50, gapMs + (note.startBeat + note.duration) * 50];
    const hit = blocks.filter(b => b.hit && b.fromMs >= from - 1 && b.fromMs < to).reduce((sum, b) => sum + Math.min(b.toMs, to) - b.fromMs, 0);
    return [note.syllable.trim(), Math.round(hit / (to - from) * 100)];
  }));
}

/** Sings the song from its start to the end of the chart. */
async function sing(o: Opened): Promise<void> {
  o.key('M');
  await settle();
  o.session.seek(0);
  o.session.togglePlayback();
  await o.pass(9000);
  o.session.togglePlayback();
  await o.pass(200);
}

describe('singing along', () => {
  test('the same voice gives the same trail and the same result, and nothing in the song changes', async () => {
    const runs = await Promise.all([openToSing(), openToSing()]);
    for (const o of runs) await sing(o);
    const [first, second] = runs.map(o => o.session.voices.sung) as [SungTrack, SungTrack];
    assert.ok(first.timesMs.length > 100);
    assert.deepEqual([second.timesMs, second.pitches], [first.timesMs, first.pitches]);
    const heard = voice.filter(([, note]) => note !== null);
    assert.deepEqual([first.timesMs, first.pitches], [heard.map(v => v[0]), heard.map(v => v[1])]);

    const easy = marks(runs[0]!, 3);
    const hard = marks(runs[0]!, 1);
    for (const name of ['right', 'octave', 'sharp', 'vibrato']) assert.ok(easy[name]! > 75 && hard[name]! > 75, `${name} ${easy[name]} ${hard[name]}`);
    assert.ok(easy['flat']! > 75 && hard['flat']! < 15, 'two semitones beside it');
    assert.deepEqual([easy['wrong']! < 15, easy['silent'], easy['breathy']], [true, 0, 0]);
    assert.ok(hard['slide']! > 15 && hard['slide']! < 60 && easy['slide']! > hard['slide']!);
    assert.deepEqual(marks(runs[1]!, 1), hard);
    assert.equal(runs[0]!.session.state.saving, 'saved');
  });

  test('the notes are hollow and the trail is drawn while it is on; switched off, the trail stays until it is cleared', async () => {
    const o = await openToSing();
    await sing(o);
    let scene = o.session.scene(DEFAULT_THEME);
    assert.deepEqual([scene.hollow, scene.mic, scene.tolerance], [true, o.session.voices.sung, 3]);
    o.key('M');
    await settle();
    scene = o.session.scene(DEFAULT_THEME);
    assert.deepEqual([scene.hollow, scene.mic, o.audio.openMic], [false, o.session.voices.sung, null]);
    o.key('Shift+M');
    assert.equal(o.session.scene(DEFAULT_THEME).mic, null);
    o.key('Shift+M');
    o.session.voices.clearSung();
    assert.deepEqual([o.session.scene(DEFAULT_THEME).mic, o.session.state.hasSung], [null, false]);
  });

  test('what was sung is exported with each note and every pitch; the song stays as it is', async () => {
    const o = await openToSing();
    await o.session.voices.exportSung();
    assert.equal(o.engine.trail, null, 'nothing was sung');
    await sing(o);
    const before = o.notes();
    await o.session.voices.exportSung();
    const trail = JSON.parse(JSON.stringify(o.engine.trail)) as ReturnType<typeof trailFile>;
    assert.deepEqual([o.toast(), o.notes()], ["Saved in the app's data folder: downloads/mic_trail_song_1.json", before]);
    assert.equal(trail.rawSamples.length, o.session.voices.sung.timesMs.length);
    const of = Object.fromEntries(Object.values(trail.noteHits).map(hit => [hit.target.text.trim(), hit]));
    assert.ok(of['right']!.hitRate > 75 && of['octave']!.hitRate > 75 && of['wrong']!.hitRate < 15 && of['silent'] === undefined);
    assert.equal(of['right']!.samples.filter(s => s.isHit).length, of['right']!.hitSamples);
    assert.deepEqual(Object.keys(trail.rawSamples[0]!), ['time', 'freq', 'rawMidi', 'smoothed']);
    assert.ok(trail.rawSamples.some(s => s.rawMidi !== s.smoothed));
    o.engine.failure = 'disk full';
    await o.session.voices.exportSung();
    assert.equal(o.toast(), "That didn't work: disk full");
  });

  test('what is sung again takes the place of what was there, also round after round in a loop', async () => {
    const o = await openToSing();
    await sing(o);
    const before = [...o.session.voices.sung.timesMs];
    o.session.seek(1000);
    o.key('Shift+L');
    await sing(o);
    assert.deepEqual(o.session.voices.sung.timesMs, before);

    const track = new SungTrack();
    for (const [ms, pitch] of [[0, 60], [33, 60], [66, 60], [100, 60], [133, 60]] as const) track.add(ms, pitch);
    for (const [ms, pitch] of [[30, 62], [63, null], [96, 62]] as const) track.add(ms, pitch);
    assert.deepEqual([track.timesMs, track.pitches], [[0, 30, 96, 100, 133], [60, 62, 62, 60, 60]]);
  });

  test('what belongs to the user is kept for all songs; what isn\'t ours is ignored', async () => {
    const o = await openToSing(({ audio }) => audio.mics.push({ id: 'right|USB mic', name: 'Right', isDefault: false }));
    o.key('M');
    await settle();
    await o.session.voices.chooseMicrophone('right|USB mic');
    o.session.voices.setGain(1.5);
    o.session.voices.setTolerance(1);
    assert.deepEqual([o.audio.openMic, o.audio.gain], ['right|USB mic', 1.5]);
    const kept = o.settings.values.get(settingKeys.voices)!;
    assert.deepEqual(readVoices(kept), { micId: 'right|USB mic', micGain: 1.5, tolerance: 1, pitchLine: false });
    const again = await openToSing(({ audio, settings }) => {
      audio.mics.push({ id: 'right|USB mic', name: 'Right', isDefault: false });
      settings.values.set(settingKeys.voices, kept);
    });
    again.key('M');
    await settle();
    assert.deepEqual([again.audio.openMic, again.audio.gain, again.session.state.tolerance], ['right|USB mic', 1.5, 1]);
    for (const foreign of [null, 'x', '[]', 'null', '{"micId":7,"micGain":9,"tolerance":4,"pitchLine":"yes"}']) {
      assert.deepEqual(readVoices(foreign), { micId: null, micGain: 1, tolerance: 3, pitchLine: false });
    }
  });

  test('no microphone, one that doesn\'t open, one that is pulled out', async () => {
    const none = await openToSing(({ audio }) => (audio.mics = []));
    none.key('M');
    await settle();
    assert.deepEqual([none.session.state.singing, none.toast()], [false, 'No microphone is connected']);

    const refused = await openToSing();
    refused.audio.failure = 'It is busy';
    refused.key('M');
    await settle();
    assert.deepEqual([refused.session.state.singing, refused.session.state.micOpen, refused.toast()], [false, 'no', "The microphone doesn't open: It is busy"]);

    const pulled = await openToSing(({ audio }) => audio.mics.push({ id: 'built-in', name: 'Built-in', isDefault: false }));
    pulled.key('M');
    await settle();
    pulled.audio.unplug('left|USB mic');
    await settle();
    assert.deepEqual([pulled.session.state.singing, pulled.audio.openMic, pulled.toast()], [true, 'built-in', 'The microphone was unplugged. Now it is: Built-in']);
    pulled.audio.unplug('built-in');
    await settle();
    assert.deepEqual([pulled.session.state.singing, pulled.session.state.micOpen, pulled.toast()], [false, 'no', 'The microphone was unplugged']);
  });

  test('switched on and off quickly, it ends as it was asked last; a closed song has no microphone', async () => {
    const o = await openToSing();
    for (let i = 0; i < 3; i++) o.key('M');
    await settle();
    assert.equal(o.audio.openMic, 'left|USB mic');
    assert.equal(await o.session.close(), true);
    await settle();
    assert.equal(o.audio.openMic, null);
  });
});

describe('the singer\'s voice', () => {
  const track = { timesMs: [1000, 1025, 1050, 1200, 1225, 1250], pitches: [48, 48, 48, 74, 74, 74], stepMs: 25 };
  const openWithVoice = (prepare?: Parameters<typeof open>[1]) => open(chart(...LINES), prepare, { pitches: () => track });
  const asked = (o: Opened, what: string) => o.audio.calls.filter(call => call.startsWith(what));

  test('the trace is worked out once, drawn in the octave of the notes, and singing along ends it', async () => {
    const o = await openWithVoice();
    assert.deepEqual(asked(o, 'trace'), []);
    o.key('V');
    assert.equal(o.session.state.traceLoading, true);
    await settle();
    assert.deepEqual([o.session.state.traceLoading, o.session.scene(DEFAULT_THEME).hollow], [false, true]);
    assert.deepEqual(Array.from(o.session.scene(DEFAULT_THEME).voice!.pitches), [60, 60, 60, 62, 62, 62]);
    o.key('Shift+V');
    assert.deepEqual([o.session.scene(DEFAULT_THEME).voice, o.session.scene(DEFAULT_THEME).hollow], [null, true]);
    o.key('Shift+V');
    o.key('M');
    await settle();
    assert.deepEqual([o.session.scene(DEFAULT_THEME).voice, o.session.state.tracing, o.session.state.singing], [null, false, true]);
    o.key('V');
    await settle();
    assert.deepEqual([o.session.state.singing, o.audio.openMic, asked(o, 'trace')], [false, null, ['trace of vocals']]);
  });

  test('from the edited vocals it goes back to the mix', async () => {
    const o = await openWithVoice(({ engine }) => (engine.songs['song']!.edited = []));
    o.session.setSource('edited');
    o.key('V');
    await settle();
    assert.equal(o.session.state.source, 'original');
  });

  test('a note is made from the trace where it is clicked', async () => {
    const o = await open(chart(': 0 4 60 Hel', ': 40 4 60 lo'), undefined, {
      pitches: () => ({ timesMs: Array.from({ length: 40 }, (_, i) => 2000 + i * 25), pitches: Array.from({ length: 40 }, (_, i) => (i < 20 ? 62 : 65)), stepMs: 25 }),
    });
    o.key('V');
    await settle();
    o.session.pointer.menu({ ...pointAt(o.session, 25, 62), button: 2 });
    const add = o.session.menu()!.parts.flatMap(p => (p.kind === 'entries' ? p.entries : [])).find(e => e.text.key === 'editor.add_traced');
    o.session.act(add!.action);
    assert.deepEqual(o.notes(), [': 0 4 60 Hel', ': 20 10 62 word_', ': 40 4 60 lo']);
  });

  test('a song without vocals has neither; a failure is told and the tool goes off', async () => {
    const without = await openWithVoice(({ engine }) => (engine.sources = { has_vocals: false }));
    without.key('V');
    assert.deepEqual([without.session.state.tracing, without.toast()], [false, "This song doesn't have that sound"]);
    without.session.voices.togglePitchLine();
    assert.equal(without.session.state.pitchLine, false);

    const o = await openWithVoice();
    o.audio.failure = 'No memory';
    o.key('V');
    o.session.voices.togglePitchLine();
    await settle();
    assert.deepEqual([o.session.state.tracing, o.session.state.pitchLine, o.toast()], [false, false, "The voice can't be shown: No memory"]);
  });

  test('the pitch line stays on for the next song; what was sung again has its own', async () => {
    const o = await openWithVoice();
    o.session.voices.togglePitchLine();
    await settle();
    assert.deepEqual([o.session.scene(DEFAULT_THEME).pitchLine, o.session.scene(DEFAULT_THEME).recordedPitchLine], [track, null]);
    const { values } = o.settings;
    const next = await openWithVoice(({ engine, settings }) => {
      settings.values.set(settingKeys.voices, values.get(settingKeys.voices)!);
      Object.assign(engine.songs['song']!, { edited: [], cleanup: [{ start_ms: 1100, end_ms: 1230, patched: true }] });
    });
    await settle();
    assert.deepEqual(asked(next, 'line'), ['line of vocals', 'line of edited']);
    assert.deepEqual([next.session.scene(DEFAULT_THEME).pitchLine, next.session.scene(DEFAULT_THEME).recordedPitchLine?.timesMs], [track, [1200, 1225]]);
  });
});
