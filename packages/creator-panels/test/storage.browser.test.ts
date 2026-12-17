import assert from 'node:assert/strict';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium } from '../../dj-panels/test/browser/chromium.ts';
import { openWindows } from './browser/open.ts';

const chromium = findChromium();

describe('storage and the song format, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let on: Awaited<ReturnType<typeof openWindows>>;
  before(async () => void (on = await openWindows(chromium!)));
  after(async () => {
    const complaints = on?.page.complaints ?? [];
    await on?.page.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  describe('how songs are saved', () => {
    const shown = () => on.page.js('[...document.querySelectorAll("select")].map(one => one.value)');

    test('a change is saved at once, with what else is set now', async () => {
      await on.show('format');
      assert.deepEqual(await shown(), ['720', 'mp3']);
      await on.page.js('test.engine.settings = { ...test.engine.settings, folder: "/elsewhere" }');
      await on.pick(0, '1080');
      await on.pick(1, 'ogg');
      assert.equal((await on.calls()).at(-1), 'saveSongSettings {"folder":"/elsewhere","video_height":1080,"audio_format":"ogg"}');
      assert.deepEqual(await shown(), ['1080', 'ogg']);
    });

    test('one that fails goes back', async () => {
      await on.show('format', {}, 'engine => { engine.failures.saveSongSettings = "The disk is full"; }');
      await on.pick(1, 'ogg');
      assert.deepEqual([await on.text('[role="alert"]'), await shown()], ['The disk is full', ['720', 'mp3']]);
    });
  });

  describe('storage', () => {
    const PROJECTS = '[data-of="projects"] > li';
    const MODELS = '[data-of="models"] > li';
    const bin = (name: string) => `[aria-label="Delete: ${name}"]`;
    const question = () => on.page.js<string>('document.querySelectorAll("dialog")[1]?.textContent');
    const answer = async (yes: boolean) => {
      await on.page.js(`document.querySelectorAll('dialog')[1].querySelector('.ukc-foot .${yes ? 'stop' : 'plain'}').click()`);
      await on.wait();
    };
    beforeEach(async () => {
      await on.show('storage', { open: 'library' });
      await on.calls();
    });

    test('what there is, newest or largest first', async () => {
      const first = () => on.text(`${PROJECTS} .ellipsis`);
      assert.deepEqual([await on.count(PROJECTS), await on.count(MODELS), await first()], [5, 4, 'ABBA – Honey']);
      assert.match((await on.text('section[aria-label="Projects"]'))!, /519 MB/);
      await on.pick(0, 'large');
      assert.equal(await first(), 'Queen – Bohemian');
    });

    test('not the one in the editor, not one in the queue, and no model while a song is made', async () => {
      assert.deepEqual([await on.isOff(bin('Queen – Bohemian')), await on.isOff(bin('Maanam – Kocham cię')), await on.isOff(bin('ABBA – Honey'))], [true, true, false]);
      assert.equal(await on.isOff(bin('Note model (GAME)')), true);
    });

    test('a song that is in the library: where it stays is said first; a no deletes nothing', async () => {
      await on.click(bin('ABBA – Honey'));
      assert.match(await question(), /stays in your library, in \/songs\/ABBA - Honey\..*Frees 96 MB/);
      await answer(false);
      assert.deepEqual([await on.calls(), await on.told(), await on.count('dialog')], [['getSongOutput new'], [], 1]);
      await on.click(bin('ABBA – Honey'));
      await answer(true);
      assert.deepEqual(await on.calls(), ['getSongOutput new', 'deleteSession new', 'getStorageInfo']);
      assert.deepEqual([await on.told(), await on.count(PROJECTS)], [['deleted new'], 4]);
    });

    test('a song that is nowhere else, one without notes, and one of the library', async () => {
      await on.click(bin('Band – Song'));
      assert.match(await question(), /in no songs folder: its notes and lyrics are gone for good/);
      await answer(false);
      await on.click(bin('Without a name'));
      assert.match(await question(), /It has no notes yet/);
      await answer(false);
      await on.show('storage');
      await on.click(bin('Queen – Bohemian'));
      assert.match(await question(), /stays in your library as it was last saved/);
    });

    test('what the engine refuses is told, and the list is read again', async () => {
      await on.page.js('test.engine.failures.deleteSession = "This song is in the processing queue"');
      await on.click(bin('Band – Song'));
      await answer(true);
      assert.equal(await on.text('[role="alert"]'), 'This song is in the processing queue');
      assert.deepEqual([(await on.calls()).at(-1), await on.told()], ['getStorageInfo', []]);
    });

    test('models: needed again or not, shared or not', async () => {
      await on.show('storage', {}, 'engine => { engine.projects.delete("queued"); }');
      await on.calls();
      await on.click(bin('Note model (GAME)'));
      const game = await question();
      assert.match(game, /has to be downloaded again/);
      assert.doesNotMatch(game, /other programs/);
      await answer(false);
      await on.click(bin('Stock MMS aligner'));
      assert.match(await question(), /does not need it.*other programs.*Frees 1\.2 GB/);
      await answer(true);
      assert.deepEqual([await on.calls(), await on.count(MODELS)], [['deleteModelCache /cache/hf/mms', 'getStorageInfo'], 3]);
    });

    test('leftovers and files for troubleshooting', async () => {
      await on.click('[data-do="orphans"]');
      await answer(true);
      assert.equal(await on.text('dialog [role="status"]'), 'Deleted files: 2');
      await on.click('[data-do="debug"]');
      await answer(true);
      assert.deepEqual(await on.calls(), ['cleanupOrphans', 'getStorageInfo', 'cleanupDebugData', 'getStorageInfo']);
      assert.deepEqual([await on.count('[data-do="orphans"]'), await on.count('[data-do="debug"]')], [0, 0]);
    });

    test('folders open in the system\'s file manager', async () => {
      await on.click('[aria-label="Open the folder: Projects"]');
      assert.deepEqual(await on.told(), ['folder /data/sessions']);
    });
  });
});
