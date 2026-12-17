/** Nothing is downloaded without a yes, and a tool goes on by itself once what it needs is there. */
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { EngineError } from '@uk/engine-client';
import { FakeEngine, WHISPER, WORD_MODEL } from '../demo/fakes.ts';
import { DownloadDeclined, Downloads, downloadsOf, sizeText } from '../src/downloads.ts';
import { LINES, chart, open, settle } from './helpers.ts';

/** An engine that hasn't these, a call that needs them, and who asks. */
function asking(...missing: (typeof WHISPER)[]) {
  const engine = new FakeEngine({});
  engine.missing = missing;
  const downloads = new Downloads(engine);
  let made = 0;
  const call = async () => {
    made++;
    if (engine.missing.length) throw new EngineError(409, 'download first', engine.missing);
    return 'the words';
  };
  return { engine, downloads, call, made: () => made };
}

describe('asking before a download', () => {
  test('yes: one after another, with how far it is; then the call is made again', async () => {
    const { engine, downloads, call, made } = asking(WORD_MODEL, WHISPER);
    const answer = downloads.withDownloads(call);
    await settle();
    assert.deepEqual([downloads.offer?.downloads.map(d => d.id), downloads.offer?.now, engine.calls], [['words-pl', 'whisper-medium'], null, []]);
    downloads.accept();
    downloads.accept();
    engine.stepDownload(40);
    assert.deepEqual(downloads.offer?.now, { id: 'words-pl', percent: 40 });
    engine.stepDownload(100);
    assert.deepEqual([[...downloads.offer!.there], downloads.offer?.now], [['words-pl'], { id: 'whisper-medium', percent: 0 }]);
    engine.stepDownload(100);
    assert.equal(downloads.offer, null);
    assert.deepEqual([await answer, made(), engine.calls], ['the words', 2, ['download words-pl', 'download whisper-medium']]);
  });

  test('no, also in the middle of it: the call fails, and it is known why', async () => {
    const { engine, downloads, call, made } = asking(WHISPER);
    const refused = assert.rejects(downloads.withDownloads(call), DownloadDeclined);
    await settle();
    downloads.decline();
    await refused;
    assert.deepEqual([downloads.offer, engine.calls, made()], [null, [], 1]);

    const stopped = assert.rejects(downloads.withDownloads(call), /download first/);
    await settle();
    downloads.accept();
    engine.stepDownload(10);
    downloads.decline();
    await stopped;
    assert.deepEqual(engine.calls, ['download whisper-medium', 'download whisper-medium stopped']);
  });

  test('it breaks off: said so, and a second yes goes on with what is missing', async () => {
    const { engine, downloads, call } = asking(WORD_MODEL, WHISPER);
    const answer = downloads.withDownloads(call);
    await settle();
    downloads.accept();
    engine.stepDownload(100);
    engine.downloadFailure = 'The connection was lost';
    engine.stepDownload(30);
    assert.deepEqual([downloads.offer?.error, downloads.offer?.now], ['The connection was lost', null]);
    downloads.accept();
    assert.equal(downloads.offer?.error, null);
    engine.stepDownload(100);
    assert.equal(await answer, 'the words');
    assert.deepEqual(engine.calls, ['download words-pl', 'download whisper-medium', 'download whisper-medium']);
  });

  test('two calls that need it: one question', async () => {
    const { engine, downloads, call } = asking(WHISPER);
    let told = 0;
    const stop = downloads.onOffer(() => told++);
    const both = Promise.all([downloads.withDownloads(call), downloads.withDownloads(call)]);
    await settle();
    assert.equal(told, 1);
    stop();
    downloads.accept();
    engine.stepDownload(100);
    assert.deepEqual(await both, ['the words', 'the words']);
    assert.equal(engine.calls.length, 1);
  });

  test('what came and is asked for once more isn\'t the remedy: no endless questions', async () => {
    const engine = new FakeEngine({});
    engine.missing = [WHISPER];
    const downloads = new Downloads(engine);
    const answer = assert.rejects(downloads.withDownloads(async () => { throw new EngineError(409, 'download first', [WHISPER]); }), /download first/);
    await settle();
    downloads.accept();
    engine.stepDownload(100);
    await answer;
    assert.equal(downloads.offer, null);
  });

  test('other errors are none of its business', async () => {
    const { downloads } = asking();
    await assert.rejects(downloads.withDownloads(async () => { throw new Error('busy'); }), /busy/);
    assert.deepEqual([downloadsOf(new Error('busy')), downloadsOf(null), downloadsOf('x')], [[], [], []]);
  });

  test('the size in the user\'s way of writing numbers', () => {
    assert.deepEqual([sizeText([WORD_MODEL], 'en'), sizeText([WORD_MODEL, WHISPER], 'pl'), sizeText([{ ...WHISPER, bytes: 30_200 }], 'en'), sizeText([{ ...WHISPER, bytes: 88_400_000 }], 'de')],
      ['1.3 GB', '2,8 GB', '1 MB', '88 MB']);
  });
});

describe('in the editor', () => {
  const ready = async () => {
    const o = await open(chart(...LINES), ({ engine }) => (engine.missing = [WHISPER]));
    o.session.regenerate.open({ startMs: 2000, endMs: 3000, of: 'loop' });
    return o;
  };

  test('a tool asks, downloads and goes on by itself', async () => {
    const { session, engine } = await ready();
    const heard = session.regenerate.recognize();
    await settle();
    assert.deepEqual(session.downloads.offer?.downloads.map(d => d.name), ['Whisper (medium)']);
    session.downloads.accept();
    engine.stepDownload(100);
    await heard;
    assert.equal(engine.calls.filter(call => call.startsWith('words')).length, 2);
    assert.deepEqual([session.downloads.offer, session.state.regenerate?.words, session.state.regenerate?.error], [null, 'hel-lo world', null]);
  });

  test('no: the panel is as it was, without an error', async () => {
    const { session } = await ready();
    const heard = session.regenerate.recognize();
    await settle();
    session.downloads.decline();
    await heard;
    const { doing, error, words } = session.state.regenerate!;
    assert.deepEqual([doing, error, words], [null, null, '']);
  });

  test('closing the song is a no', async () => {
    const { session, engine } = await ready();
    const heard = session.regenerate.recognize();
    await settle();
    session.downloads.accept();
    await session.close();
    await heard;
    assert.deepEqual([session.downloads.offer, engine.calls.filter(c => c.startsWith('download'))], [null, ['download whisper-medium', 'download whisper-medium stopped']]);
  });
});
