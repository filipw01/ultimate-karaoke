import { test } from 'node:test';
import assert from 'node:assert/strict';
import { claimPreview, playbackError, previewErrorText } from './youtubePreview.js';

test('starting a preview stops the one playing, even in another search', () => {
  const stopped = [];
  const releaseFirst = claimPreview(() => stopped.push('first'));
  const releaseSecond = claimPreview(() => stopped.push('second'));
  assert.deepEqual(stopped, ['first']);
  releaseFirst();                     // the first one's own close comes later: it doesn't release the second
  claimPreview(() => stopped.push('third'));
  assert.deepEqual(stopped, ['first', 'second']);
  releaseSecond();
});

test('a preview that ended by itself is not stopped again', () => {
  const stopped = [];
  const release = claimPreview(() => stopped.push('closed'));
  release();
  const releaseNext = claimPreview(() => stopped.push('next'));
  assert.deepEqual(stopped, []);
  releaseNext();
});

test('claiming again with the same stop does not stop itself', () => {
  let calls = 0;
  const stop = () => calls++;
  claimPreview(stop);
  const release = claimPreview(stop);
  assert.equal(calls, 0);
  release();
});

test("the backend's reasons are shown as they are, other failures in plain words", () => {
  assert.equal(previewErrorText(new Error('API error 400: This video is private, so it can\'t be downloaded.')),
               "This video is private, so it can't be downloaded.");
  const plain = "Couldn't load the preview. Try again, or open the video on YouTube.";
  assert.equal(previewErrorText(new Error('API error 500: Internal Server Error')), plain);
  assert.equal(previewErrorText(new TypeError('Load failed')), plain);   // the backend isn't running
  assert.equal(previewErrorText(null), plain);
});

test('playback errors in plain words', () => {
  assert.match(playbackError({ code: 2 }), /internet connection/);
  assert.equal(playbackError({ code: 3 }), "This video can't be played in the app.");
  assert.equal(playbackError({ code: 4 }), "This video can't be played in the app.");
  assert.equal(playbackError(null), 'The preview stopped. Try again.');
});
