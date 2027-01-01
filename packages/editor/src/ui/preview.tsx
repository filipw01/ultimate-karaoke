import { namesOf } from '@uk/editor-model';
import { blurPicture, createPainter, createScreen, drawScreen, receive } from '@uk/game-view';
import type { Painter, Picture, Surroundings } from '@uk/game-view';
import { createEffect, createMemo, onSettled, untrack } from 'solid-js';
import { nameOf } from '../notices.ts';
import { say } from '../texts.ts';
import type { TextKey } from '../texts.ts';
import { songForTv } from '../tv.ts';
import { useEditor } from './context.ts';
import { Lyrics } from './lyrics.tsx';

/** The game is laid out for a TV and then made small, so that everything stands where it will. */
const TV_WIDTH = 1280;
const TV_HEIGHT = 720;
const NONE: Surroundings['pictures'] = { logo: null, cover: null, blurred: null, background: null };

/** The song as the TV shows it, at the playhead. What is being dragged moves here too. */
export function Preview() {
  const { session, state, t, onFrame } = useEditor();
  let canvas!: HTMLCanvasElement;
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
    receive(screen, { type: 'stage', state: 'Playing', countdown: 0, speedDrop: 0, hasVideo: false });

    draw = () => {
      const { editor } = session.stage;
      const of = [editor.chart, editor.song, editor.songDurationSec, t('editor.singer_n', 1)];
      if (of.some((value, i) => value !== shown[i])) {
        shown = of;
        const names = namesOf(editor);
        receive(screen, songForTv(editor, [say(t, nameOf(names, 1)), say(t, nameOf(names, 2))]));
      }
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

  return (
    <>
      <section class="uke-preview">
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
