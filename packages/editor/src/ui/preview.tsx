import { namesOf } from '@uk/editor-model';
import { blurPicture, createPainter, createScreen, drawScreen, receive } from '@uk/game-view';
import type { Painter, Picture, Surroundings } from '@uk/game-view';
import { createEffect, createMemo, onSettled, untrack } from 'solid-js';
import { nameOf } from '../notices.ts';
import { say } from '../texts.ts';
import type { TextKey } from '../texts.ts';
import { SongVideo } from '../song-video.ts';
import { songForTv } from '../tv.ts';
import { useEditor } from './context.ts';
import { Lyrics } from './lyrics.tsx';

/** The game is laid out for a TV and then made small, so that everything stands where it will. */
const TV_WIDTH = 1280;
const TV_HEIGHT = 720;
/** The playhead stands if it has not moved for so long. */
const RESTS_MS = 60;
const NONE: Surroundings['pictures'] = { logo: null, cover: null, blurred: null, background: null };

/** The song as the TV shows it, at the playhead. What is being dragged moves here too. */
export function Preview() {
  const { session, state, t, onFrame, songVideo } = useEditor();
  let canvas!: HTMLCanvasElement;
  let video!: SongVideo;
  let painter!: Painter;
  let draw = () => {};
  const screen = createScreen();
  let pictures = NONE;
  const addresses = createMemo(() => (state().files ? [session.song.picture('cover'), session.song.picture('background')] as const : null));
  const loaded = createMemo(() => addresses()?.join('\n'));

  onSettled(() => {
    painter = createPainter(canvas.getContext('2d')!);
    // The language files of the game are merged with the editor's by whoever gives `t`
    const text = (key: string) => t(key as TextKey);
    let shown: readonly unknown[] = [];
    let hasVideo: boolean | null = null;
    let moved = { ms: NaN, atMs: -Infinity };
    /** The video follows the playhead, and the game leaves its ground out where there is a picture. */
    const follow = () => {
      const { playheadMs: ms, playing } = session.playback;
      const now = performance.now();
      // Played, but not heard yet, or held by the pointer: it stands
      if (ms !== moved.ms) moved = { ms, atMs: Number.isNaN(moved.ms) ? -Infinity : now };
      const { shuttle, speed } = session.state;
      const rate = shuttle || (playing ? speed : 0);
      video.follow({ sec: ms / 1000, rate: now - moved.atMs < RESTS_MS ? Math.max(0, rate) : 0 });
      if (video.isShown !== hasVideo) {
        hasVideo = video.isShown;
        receive(screen, { type: 'stage', state: 'Playing', countdown: 0, speedDrop: 0, hasVideo });
      }
      // At once, without fading: a playhead that stands draws no more frames
      if (hasVideo) screen.showsGround = false;
    };

    draw = () => {
      const { editor } = session.stage;
      const of = [editor.chart, editor.song, editor.songDurationSec, t('editor.singer_n', 1)];
      if (of.some((value, i) => value !== shown[i])) {
        shown = of;
        const names = namesOf(editor);
        receive(screen, songForTv(editor, [say(t, nameOf(names, 1)), say(t, nameOf(names, 2))]));
      }
      follow();
      const nowSec = performance.now() / 1000;
      const sec = session.playback.playheadMs / 1000;
      receive(screen, { type: 'tick', atCoreSec: nowSec, displaySec: sec, clockSec: sec, speed: 1, running: false, scores: [], levels: [], beats: [] });
      drawScreen(painter, screen, {
        width: TV_WIDTH, height: TV_HEIGHT, scale: canvas.width / TV_WIDTH, t: text, appName: '', pictures, showPlayhead: false, showPaused: false,
      }, nowSec);
    };
    const endFrames = onFrame(() => draw());
    const resized = new ResizeObserver(() => {
      canvas.width = Math.round(canvas.clientWidth * devicePixelRatio);
      canvas.height = Math.round(canvas.width * TV_HEIGHT / TV_WIDTH);
      draw();
    });
    resized.observe(canvas);
    if (!untrack(state).files) void session.song.load('files');
    return () => {
      draw = () => {};
      video.close();
      endFrames();
      resized.disconnect();
    };
  });

  createEffect(loaded, () => {
    const now = untrack(addresses);
    if (!now) return;
    let isOld = false;
    void Promise.all(now.map(load)).then(([cover, background]) => {
      if (isOld) return;
      pictures = { logo: null, cover: cover ?? null, blurred: cover ? blurPicture(painter, cover) : null, background: background ?? null };
      draw();
    });
    return () => void (isOld = true);
  });

  // `status` tells when the engine has put another video into the folder
  const wanted = createMemo(() => {
    const { files } = state();
    return files && { isOn: files.output.include_video, url: files.output.video_url, status: files.output.video_status };
  }, { equals: (a, b) => a?.isOn === b?.isOn && a?.url === b?.url && a?.status === b?.status });
  createEffect(wanted, (now, before) => {
    if (!now) return;
    // The first save of an open song says that the video is there, as it was
    if (before && video.isShown && before.status === null && before.isOn === now.isOn && before.url === now.url) return;
    video.open(now.isOn ? untrack(songVideo) : []);
  });
  createEffect(() => state().files?.output.video_gap ?? 0, gapSec => {
    video.gapSec = gapSec;
    draw();
  });

  return (
    <>
      <section class="uke-preview">
        <video ref={el => (video = new SongVideo(el, () => draw()))} aria-hidden="true" tabindex={-1} />
        <canvas ref={el => (canvas = el)} role="img" aria-label={t('editor.preview')} />
      </section>
      <Lyrics />
    </>
  );
}

async function load(address: string | null): Promise<Picture | null> {
  if (!address) return null;
  const image = new Image();
  image.src = address;
  try {
    await image.decode();
    return { image, width: image.naturalWidth, height: image.naturalHeight };
  } catch {
    return null;
  }
}
