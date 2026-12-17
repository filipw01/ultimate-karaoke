/** The game as the layer of the app shows it in single-screen mode: the real @uk/game-view with a made-up song, the bar over it. */
import type { JSX } from '@solidjs/web';
import { createEffect, onSettled } from 'solid-js';
import { createFakeCore } from '../../game-view/demo/fake-core.ts';
import texts from '../../game-view/demo/texts.en.json';
import { createPainter, createScreen, drawScreen, isMoving, receive, warmUp } from '../../game-view/src/index.ts';
import type { Surroundings } from '../../game-view/src/index.ts';
import chart from '../../../fixtures/charts/note-types.txt?raw';
import type { GamePlayerView } from '../src/index.ts';

export function Game(props: { view: GamePlayerView; children: JSX.Element }) {
  let canvas!: HTMLCanvasElement;
  const screen = createScreen();
  let changed = true;
  const core = createFakeCore({ 'note-types': chart }, message => {
    receive(screen, message);
    changed = true;
  });
  createEffect(() => props.view.state, state => {
    if (core.state !== state) core.go(state === 'Loaded' ? 'Idle' : state);
  });
  onSettled(() => {
    const painter = createPainter(canvas.getContext('2d')!);
    const around: Surroundings = {
      width: innerWidth, height: innerHeight, scale: devicePixelRatio, pictures: { logo: null, cover: null, blurred: null, background: null },
      showPlayhead: false, appName: 'Ultimate Karaoke', t: key => (texts as Record<string, string>)[key] ?? key,
    };
    canvas.width = Math.round(innerWidth * devicePixelRatio);
    canvas.height = Math.round(innerHeight * devicePixelRatio);
    core.load('note-types', 2);
    warmUp(painter, screen, around);
    let next = 0;
    const frame = () => {
      const nowSec = performance.now() / 1000;
      core.run(nowSec);
      if (changed || isMoving(screen, nowSec)) {
        changed = false;
        drawScreen(painter, screen, around, nowSec);
      }
      next = requestAnimationFrame(frame);
    };
    frame();
    return () => cancelAnimationFrame(next);
  });
  return (
    <div class="full-game">
      <canvas ref={el => (canvas = el)} />
      <div class="over">{props.children}</div>
    </div>
  );
}
