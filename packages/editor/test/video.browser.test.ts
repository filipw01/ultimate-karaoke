import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, before, describe, test } from 'node:test';
import { findChromium, openPage } from '../../sofa/test/browser/chromium.ts';
import type { OpenPage } from '../../sofa/test/browser/chromium.ts';

const chromium = findChromium();
const pictures = process.env['EDITOR_PICTURES'];
const FPS = 25;

/** 60 s of stripes that say the number of the frame, the lowest bit on the left; with a tone, so that there would be something to hear. */
function makeClip(): string | null {
  const folder = mkdtempSync(join(tmpdir(), 'clip-'));
  try {
    const file = join(folder, 'clip.webm');
    execFileSync('ffmpeg', [
      '-v', 'error', '-f', 'lavfi', '-i', `color=black:s=192x108:r=${FPS}:d=60,format=gray,geq=lum='16+219*mod(floor(N/pow(2\\,floor(X/16)))\\,2)'`,
      '-f', 'lavfi', '-i', 'sine=440:d=60', '-c:v', 'libvpx', '-g', '12', '-b:v', '200k', '-pix_fmt', 'yuv420p', '-c:a', 'libopus', '-y', file,
    ]);
    return readFileSync(file).toString('base64');
  } catch {
    return null;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
const clip = chromium ? makeClip() : null;
const skip = !chromium ? 'there is no Chromium: give its path in CHROMIUM' : !clip && 'there is no ffmpeg with libvpx and libopus to make a clip';

describe("the song's own video in the preview, in a browser", { skip }, () => {
  let page: OpenPage;
  const wait = (ms: number) => page.js(`new Promise(done => setTimeout(done, ${ms}))`);
  const show = async (videos: string, song = 'song') => {
    await page.js(`test.chosen = ${videos}; test.videos.splice(0, Infinity, ...test.chosen); test.show('${song}')`);
    await wait(500);
  };
  before(async () => {
    page = await openPage(chromium!, join(import.meta.dirname, 'browser/side.tsx'));
    await page.js(`test.addVideo(${JSON.stringify(clip)}); test.clip = test.videos[0];
      test.film = () => document.querySelector('.uke-preview video');
      // The picture that is shown, as the number of its frame
      test.shown = () => {
        const canvas = Object.assign(document.createElement('canvas'), { width: 192, height: 108 });
        const context = canvas.getContext('2d', { willReadFrequently: true });
        context.drawImage(test.film(), 0, 0);
        return Array.from({ length: 12 }, (_, bit) => context.getImageData(bit * 16 + 8, 54, 1, 1).data[0] > 128 ? 2 ** bit : 0).reduce((a, b) => a + b) / ${FPS};
      };
      // The farthest the video's time and its picture are from the playhead, frame after frame
      test.watch = (ms, gap = 0) => new Promise(done => {
        const end = performance.now() + ms;
        const most = { time: 0, picture: 0, frames: 0, jumps: 0 };
        const jumped = () => most.jumps++;
        test.film().addEventListener('seeking', jumped);
        const look = () => {
          const wanted = test.session.playback.playheadMs / 1000 + gap;
          most.time = Math.max(most.time, Math.abs(test.film().currentTime - wanted));
          most.picture = Math.max(most.picture, Math.abs(test.shown() + ${0.5 / FPS} - wanted));
          most.frames++;
          if (performance.now() < end) return requestAnimationFrame(look);
          test.film().removeEventListener('seeking', jumped);
          done(most);
        };
        requestAnimationFrame(look);
      }); 0`);
    await page.size(1440, 900);
  });
  after(async () => {
    const complaints = page?.complaints ?? [];
    await page?.close();
    assert.deepEqual(complaints, [], 'no errors, no warnings of Solid');
  });
  const watch = (ms: number, gap = 0) => page.js<{ time: number; picture: number; frames: number; jumps: number }>(`test.watch(${ms}, ${gap})`);
  const near = async (what: string, ms: number, { gap = 0, within = 0.1 } = {}) => {
    const most = await watch(ms, gap);
    if (process.env['EDITOR_NUMBERS']) console.log(what, JSON.stringify(most));
    assert.ok(most.time <= within && most.picture <= within, `${what}: ${JSON.stringify(most)}`);
    return most;
  };
  /** The game's ground isn't drawn over the video. */
  const seesVideo = () => page.js<boolean>(`(() => {
    const canvas = document.querySelector('.uke-preview canvas');
    return canvas.getContext('2d').getImageData(canvas.width / 2, canvas.height * .7, 1, 1).data[3] < 255;
  })()`);
  const seek = async (ms: number) => {
    await page.js(`test.session.seek(${ms})`);
    await wait(300);
  };

  test('standing, sought, playing, stopped, at other speeds: within 0.1 s of the playhead', async () => {
    await show('[test.clip]');
    assert.equal(await seesVideo(), true);
    await near('at the start', 100);
    await seek(20_000);
    await near('sought', 100);
    await page.js('test.session.togglePlayback()');
    await wait(400);
    const most = await near('playing', 3000);
    assert.ok(most.jumps <= 1, `it goes on without jumping: ${most.jumps}`);
    await page.js('test.session.seek(40_000)');
    await wait(400);
    await near('sought while it plays', 1000);
    for (const speed of [0.5, 0.25, 1]) {
      await page.js(`test.session.setSpeed(${speed})`);
      await wait(400);
      await near(`at ${speed}`, 1200);
    }
    await page.js('test.session.togglePlayback()');
    await wait(300);
    await near('stopped', 200);
    assert.equal(await page.js('test.film().paused'), true);
  });

  test('wound with J and L it goes along; stopped, it is at the place', async () => {
    await seek(5000);
    await page.js('test.session.shuttle(1); test.session.shuttle(1)');
    await wait(500);
    await near('L L', 1500);
    await page.js('test.session.shuttle(1); test.session.shuttle(1)');
    await wait(500);
    // Eight times as fast: 0.1 s of the song are less than a frame
    await near('L four times', 1500, { within: 0.4 });
    await page.js('test.session.shuttle(0)');
    await wait(300);
    await near('K', 100);
    await seek(30_000);
    await page.js('test.session.shuttle(-1)');
    await wait(1000);
    await page.js('test.session.shuttle(0)');
    await wait(300);
    await near('J, then K', 100);
    assert.ok(await page.js<number>('test.session.playback.playheadMs') < 29_500);
  });

  test('the playhead is dragged: the picture comes along, and is there when it rests', async () => {
    await seek(10_000);
    const moved = await page.js<number>(`(async () => {
      const shown = new Set();
      const { session } = test;
      const { x } = test.pointOf({ startBeat: session.playheadBeat, duration: 0, pitch: 60 });
      for (let i = 0; i <= 30; i++) {
        session.pointer[i ? 'move' : 'down']({ x: x + i * 10, y: 4, button: 0, shift: false, mod: false, alt: false });
        await new Promise(done => setTimeout(done, 30));
        shown.add(test.shown());
      }
      return shown.size;
    })()`);
    assert.ok(moved > 5, `${moved} pictures on the way`);
    await wait(200);
    assert.ok(await page.js<number>('test.session.playback.playheadMs') > 10_500);
    await near('held', 200);
    await page.js(`test.session.pointer.up({ x: 0, y: 4, button: 0, shift: false, mod: false, alt: false })`);
    await wait(200);
    await near('let go', 100);
  });

  test('VIDEOGAP, also changed while the song is open; the video ends before the song: the ground again', async () => {
    await page.js(`test.songs.song.video = { include_video: true, video_url: '', video_gap: 2.5 }`);
    await show('[test.clip]');
    await seek(12_000);
    await near('with a gap', 100, { gap: 2.5 });
    await page.js(`test.session.song.saveVideo({ include: true, url: '', gapSec: 1 })`);
    await wait(300);
    await near('another gap', 100, { gap: 1 });
    await seek(59_500);
    assert.equal(await seesVideo(), false);
    await seek(12_000);
    assert.equal(await seesVideo(), true);
    await page.js(`test.songs.song.video = { include_video: true, video_url: '', video_gap: 0 }`);
  });

  test('it is never heard', async () => {
    assert.deepEqual(await page.js('[test.film().muted, test.film().volume]'), [true, 0]);
  });

  test('what cannot be shown is passed over; with nothing left, and without a video, the ground stays', async () => {
    const broken = `'data:video/webm;base64,AAAA'`;
    await show(`[${broken}, test.clip]`);
    assert.equal(await seesVideo(), true);
    await show(`[${broken}]`);
    assert.equal(await seesVideo(), false);
    await show('[]');
    assert.equal(await seesVideo(), false);
    await page.js(`test.songs.song.video.include_video = false`);
    await show('[test.clip]');
    assert.equal(await seesVideo(), false, 'the song leaves it out');
    await page.js(`test.songs.song.video.include_video = true`);
  });

  test('dragging notes stays smooth with the preview open', async () => {
    await page.js(`test.songs.long ??= (() => {
      const lines = Array.from({ length: 200 }, (_, i) => [0, 1, 2, 3, 4].map(k => ': ' + (i * 8 + k) + ' 1 60 la').join('\\n') + '\\n- ' + (i * 8 + 6)).join('\\n');
      return { ...structuredClone(test.songs.song), text: '#TITLE:Song\\n#ARTIST:Band\\n#BPM:300\\n#GAP:1000\\n' + lines + '\\nE' };
    })(); 0`);
    await show('[test.clip]', 'long');
    const dragged = await page.js<{ longest: number; median: number; moved: boolean }>(`(async () => {
      const { session } = test;
      session.seek(1000);
      await new Promise(done => setTimeout(done, 300));
      const at = test.pointOf(session.stage.editor.chart.notes.filter(one => 'pitch' in one)[8]);
      const press = (dx, dy) => ({ x: at.x + dx, y: at.y + dy, button: 0, shift: false, mod: false, alt: false });
      session.pointer.down(press(0, 0));
      const took = [];
      let last = performance.now();
      for (let i = 0; i < 90; i++) {
        session.pointer.move(press(i, Math.sin(i / 8) * 60));
        await new Promise(done => requestAnimationFrame(done));
        const now = performance.now();
        took.push(now - last);
        last = now;
      }
      const moved = session.stage.gesture?.moved === true;
      session.pointer.up(press(90, 0));
      took.sort((a, b) => a - b);
      return { longest: took.at(-3), median: took[45], moved };
    })()`);
    if (process.env['EDITOR_NUMBERS']) console.log('dragging a note of 1000', JSON.stringify(dragged));
    assert.equal(dragged.moved, true);
    assert.ok(dragged.median < 25 && dragged.longest < 50, JSON.stringify(dragged));
  });

  test('what it looks like', { skip: !pictures && 'EDITOR_PICTURES names no folder' }, async () => {
    mkdirSync(pictures!, { recursive: true });
    await show('[test.clip]');
    await seek(25_400);
    for (const theme of ['dark', 'light']) {
      await page.js(`document.documentElement.dataset.theme = '${theme}'`);
      await wait(100);
      writeFileSync(join(pictures!, `video-${theme}.png`), await page.picture());
    }
  });
});
