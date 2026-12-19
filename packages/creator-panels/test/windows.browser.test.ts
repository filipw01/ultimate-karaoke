import assert from 'node:assert/strict';
import { after, before, beforeEach, describe, test } from 'node:test';
import { findChromium } from '../../dj-panels/test/browser/chromium.ts';
import { openWindows } from './browser/open.ts';

const chromium = findChromium();

describe('the windows, in a browser', { skip: chromium ? false : 'there is no Chromium: give its path in CHROMIUM' }, () => {
  let on: Awaited<ReturnType<typeof openWindows>>;
  before(async () => void (on = await openWindows(chromium!)));
  after(async () => {
    const complaints = on?.page.complaints ?? [];
    await on?.page.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });

  /** In the slot with this name. */
  const choose = async (slot: string, name: string, content = 'sound') => {
    await on.page.js(`test.choose(document.querySelector('[aria-label="${slot}"] input[type=file]'), ${JSON.stringify(name)}, ${JSON.stringify(content)})`);
    await on.wait();
  };
  const CHART = 'UltraStar file (.txt)';
  const MIX = 'Whole song';
  const VOICE = 'Only the voice';
  const NOTES = '#ARTIST:ABBA\n#TITLE:Honey\n#BPM:300\n#VIDEO:v=dQw4w9WgXcQ\n: 0 4 60 a\nE';
  const FIELDS = '.ukc-names .ukc-field';

  test('Workshop shows progress and delegates actions to the host', async () => {
    await on.show('workshop');
    assert.equal(await on.count('.ukc-steps i'), 5);
    assert.equal(await on.count('.ukc-steps .complete'), 2);
    assert.equal(await on.page.js('document.querySelector(".ukc-steps").getAttribute("aria-valuenow")'), '2.4');
    await on.click('.ukc-select-job');
    await on.click('.ukc-queue header button');
    await on.click('.ukc-queue > .ukc-actions button');
    assert.deepEqual(await on.told(), ['select', 'pause', 'add']);
  });

  describe('own files', () => {
    beforeEach(() => on.show('start', { language: 'pl' }));

    test('a chart with its audio opens in the editor', async () => {
      await choose(CHART, 'honey.txt', NOTES);
      assert.match((await on.text(`[aria-label="${CHART}"]`))!, /honey\.txt.*ABBA – Honey/);
      assert.equal(await on.isOff('[data-do="chart"]'), true);
      assert.match((await on.text('.ukc-body'))!, /Now add the whole song or the voice/);
      await choose(VOICE, 'voice.wav');
      await on.click('[data-do="chart"]');
      assert.deepEqual([await on.calls(), await on.told()], [
        ['importUltrastar honey.txt - voice.wav -', 'syncSongOutput p1'], ['close', 'opened p1 {"artist":"ABBA","title":"Honey"}'],
      ]);
    });

    test('what is no chart is said at once, and can be taken away', async () => {
      await choose(CHART, 'letter.txt', 'Dear all');
      assert.match((await on.text('[role="alert"]'))!, /no UltraStar file/);
      await choose(MIX, 'song.mp3');
      assert.equal(await on.isOff('[data-do="chart"]'), true);
      await on.click(`[aria-label="Remove: ${CHART}"]`);
      assert.deepEqual([await on.count('[role="alert"]'), await on.count('[data-do="make"]')], [0, 1]);
    });

    test('the chart\'s own video as the whole song; its project goes with it', async () => {
      await choose(CHART, 'honey.txt', NOTES);
      await on.page.js(`[...document.querySelectorAll('[aria-label="${MIX}"] button')].find(one => one.textContent === 'Its own video').click()`);
      await on.wait();
      assert.deepEqual(await on.calls(), ['downloadYouTubeAudio https://www.youtube.com/watch?v=dQw4w9WgXcQ']);
      await on.page.js('test.engine.download.progress(40)');
      assert.equal(await on.page.js('document.querySelector("progress").value'), 40);
      await on.page.js('test.engine.download.done({ artist: "ABBA", title: "Honey" })');
      await on.wait();
      assert.match((await on.text(`[aria-label="${MIX}"]`))!, /ABBA - Honey\.wav.*Downloaded from YouTube/);
      await on.click(`[aria-label="Remove: ${MIX}"]`);
      assert.deepEqual(await on.calls(), ['deleteSession p1']);
    });

    test('a download that became a song stays; one that didn\'t goes with the window', async () => {
      const download = async () => {
        await choose(CHART, 'honey.txt', NOTES);
        await on.page.js(`[...document.querySelectorAll('[aria-label="${MIX}"] button')].find(one => one.textContent === 'Its own video').click()`);
        await on.wait();
        await on.page.js('test.engine.download.done()');
        await on.wait();
        await on.calls();
      };
      await download();
      await on.click('[data-do="chart"]');
      assert.deepEqual(await on.calls(), ['importUltrastar honey.txt - - p1', 'syncSongOutput p1']);
      await on.show('start');
      await download();
      await on.click('.ukc-foot .plain');
      assert.deepEqual([await on.calls(), await on.told()], [['deleteSession p1'], ['close']]);
    });

    test('own vocals: names from the file, then into the queue without separating', async () => {
      await choose(VOICE, 'Band - Song [Vocals].wav');
      assert.deepEqual([await on.value(`${FIELDS}:nth-child(1) input`), await on.value(`${FIELDS}:nth-child(2) input`)], ['Band', 'Song']);
      assert.equal(await on.count('.ukc-check'), 0, 'nothing to separate');
      await on.type(`${FIELDS}:nth-child(2) input`, 'Song 2');
      await on.click('[data-do="make"]');
      assert.match((await on.calls()).at(-1)!, /^retryQueuedSong p1 \{"from_step":"lyrics","settings":\{"lyrics":\{"language":"pl"\}\},"artist":"Band","title":"Song 2"\}$/);
      assert.deepEqual(await on.told(), ['close', 'queued p1 pl']);
    });

    test('without an artist nothing starts', async () => {
      await choose(MIX, 'whistle.mp3');
      assert.deepEqual([await on.isOff('[data-do="make"]'), await on.isOff('[data-do="empty"]')], [true, true]);
      assert.match((await on.text('.ukc-body'))!, /Enter the artist and the title/);
      await on.type(`${FIELDS}:nth-child(1) input`, 'Band');
      assert.equal(await on.isOff('[data-do="empty"]'), false);
    });

    test('an empty chart: the voice first, unless the user says no', async () => {
      await choose(MIX, 'Band - Song.mp3');
      await on.click('[data-do="empty"]');
      assert.match((await on.text('.ukc-progress'))!, /Separating the voice/);
      await on.page.js(`test.engine.separation({ phase: 'separating', message: '', percent: 30 })`);
      assert.equal(await on.page.js('document.querySelector("progress").value'), 30);
      await on.page.js(`test.engine.separation({ phase: 'done', message: '' })`);
      await on.wait();
      assert.deepEqual(await on.told(), ['close', 'opened p1 {"artist":"Band","title":"Song","language":"pl","language2":""}']);
      await on.show('start');
      await choose(MIX, 'Band - Song.mp3');
      await on.click('.ukc-check input');
      await on.click('[data-do="empty"]');
      assert.equal((await on.calls()).some(call => call.startsWith('streamExtractVocals')), false);
    });

    test('stopped: the window is as before, nothing is left in the engine', async () => {
      await choose(MIX, 'Band - Song.mp3');
      await on.click('[data-do="empty"]');
      await on.page.key('Escape');
      assert.equal(await on.count('dialog'), 1, 'it doesn\'t close while something runs');
      await on.click('.ukc-foot .stop');
      assert.deepEqual([await on.count('[role="alert"]'), await on.isOff('[data-do="empty"]'), await on.page.js('test.engine.projects.size')], [0, false, 0]);
      assert.deepEqual(await on.told(), []);
    });

    test('the engine\'s reason is told; a no to a download isn\'t', async () => {
      await choose(MIX, 'Band - Song.mp3');
      await on.page.js(`test.engine.failures.uploadAudio = 'This file has no sound'`);
      await on.click('[data-do="make"]');
      assert.equal(await on.text('[role="alert"]'), 'This file has no sound');
      await on.page.js('test.missing(); test.agree(false)');
      await on.click('[data-do="empty"]');
      assert.deepEqual([await on.count('[role="alert"]'), await on.count('dialog')], [0, 1]);
    });

    test('where it is saved', async () => {
      await on.show('start', { folders: [{ path: '/songs', label: 'Songs' }, { path: '/party', label: 'Party' }], folder: '/party' });
      await choose(VOICE, 'Band - Song.wav');
      await on.click('[data-do="make"]');
      assert.deepEqual((await on.calls()).slice(0, 3), ['getSongSettings', 'saveSongSettings {"folder":"/party","video_height":720,"audio_format":"mp3"}', 'newSession']);
    });
  });

  describe('YouTube', () => {
    const FIRST = '.ukc-videos li:nth-child(1) ';
    const search = async () => {
      await on.type('.ukc-search input', 'band song');
      await on.click('.ukc-search .ukc-row .button');
      await on.calls();
    };

    test('found, seen, the next one, chosen', async () => {
      await on.show('youtube', { action: 'Download' });
      await search();
      assert.equal(await on.count('.ukc-videos li'), 3);
      await on.click(FIRST + 'button.ukc-poster');
      await on.page.js('test.video.loaded()');
      await on.click('dialog [aria-label="Next result"]');
      assert.deepEqual(await on.page.js('test.video.calls.splice(0)'), ['start made-up-id1', 'stop made-up-id1', 'start made-up-id2']);
      assert.equal(await on.isOff('dialog [aria-label="Previous result"]'), false);
      await on.click('dialog .go');
      assert.deepEqual([await on.told(), await on.page.js('test.video.calls'), await on.count('dialog')], [['choose https://www.youtube.com/watch?v=made-up-id2'], ['stop made-up-id2'], 0]);
    });

    test('other words take the results away, and the preview stops when the list goes', async () => {
      await on.show('youtube');
      await search();
      await on.click(FIRST + 'button.ukc-poster');
      await on.page.js('test.video.calls.length = 0; test.show("start")');
      await on.wait();
      await on.show('youtube');
      await search();
      await on.type('.ukc-search input', 'band');
      assert.equal(await on.count('.ukc-videos'), 0);
    });

    test('a link is chosen as it is', async () => {
      await on.show('youtube');
      await on.type('.ukc-search input', 'https://youtu.be/dQw4w9WgXcQ');
      await on.click('.ukc-search .ukc-row .button');
      assert.deepEqual([await on.calls(), await on.told()], [[], ['choose https://youtu.be/dQw4w9WgXcQ']]);
    });

    test('an app that can\'t play one shows only the picture', async () => {
      await on.show('youtube', { withPreview: false });
      await search();
      assert.deepEqual([await on.count('button.ukc-poster'), await on.count('img.ukc-poster')], [0, 3]);
    });

    test('in a window, that window is gone while the picture is open, and back after it', async () => {
      await on.show('inDialog');
      await search();
      const seen = (what: string) => on.page.js<string>(`getComputedStyle(document.querySelector('${what}')).visibility`);
      assert.equal(await seen('#around'), 'visible');
      await on.click(FIRST + 'button.ukc-poster');
      await on.page.js('test.video.loaded()');
      assert.deepEqual([await seen('#around'), await seen('.ukc-preview'), await seen('.ukc-preview .uke-controls')], ['hidden', 'visible', 'visible']);
      const inBox = await on.page.js(`(() => {
        const box = document.querySelector('.uke-video').getBoundingClientRect();
        const there = document.elementsFromPoint(box.left + box.width / 2, box.top + box.height / 2);
        return there.filter(one => getComputedStyle(one).visibility === 'visible' && getComputedStyle(one).backgroundColor !== 'rgba(0, 0, 0, 0)').map(one => one.tagName + '.' + one.className);
      })()`);
      assert.deepEqual(inBox, [], 'nothing with a ground lies over the picture');
      await on.page.key('Escape');
      await on.wait();
      assert.deepEqual([await on.count('.ukc-preview'), await seen('#around')], [0, 'visible']);
    });
  });
});
