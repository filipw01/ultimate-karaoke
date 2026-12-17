/** The singers' screen without an app. Only here does an animation frame move the time: there is no core. */
import { blurPicture, codeClickAt, createPainter, createScreen, drawScreen, isMoving, receive, warmUp } from '../src/index.ts';
import type { GameMessage, LyricsHiding, Picture, Surroundings } from '../src/index.ts';
import { createFakeCore } from './fake-core.ts';

declare global {
  /** Put in by build.ts. */
  var FIXTURES: Record<string, string>;
  /** Ultrastar DJ's English texts for these screens. */
  var TEXTS: Record<string, string>;
  /** For driving the page from outside. */
  var demo: unknown;
}

const find = <E extends HTMLElement>(selector: string) => document.querySelector<E>(selector)!;
const canvas = find<HTMLCanvasElement>('canvas');
const painter = createPainter(canvas.getContext('2d')!);
const screen = createScreen();
let changed = true;
let showPlayhead = false;

function madeUpCover(): Picture {
  const cover = document.createElement('canvas');
  cover.width = cover.height = 500;
  const ctx = cover.getContext('2d')!;
  for (let i = 0; i < 25; i++) {
    ctx.fillStyle = `hsl(${i * 47}, 60%, ${30 + (i % 5) * 8}%)`;
    ctx.fillRect((i % 5) * 100, Math.floor(i / 5) * 100, 100, 100);
  }
  ctx.fillStyle = '#fff';
  ctx.font = '700 200px sans-serif';
  ctx.textAlign = 'center';
  ctx.fillText('♪', 250, 320);
  return { image: cover, width: 500, height: 500 };
}
const cover = madeUpCover();
const pictures = { logo: cover, cover, blurred: blurPicture(painter, cover), background: null };

const around = (): Surroundings => ({
  width: canvas.clientWidth, height: canvas.clientHeight, scale: devicePixelRatio, pictures, showPlayhead, appName: 'Ultimate Karaoke',
  t: key => TEXTS[key] ?? `⟦${key}⟧`,
});

function send(message: GameMessage) {
  receive(screen, message);
  changed = true;
  if (message.type === 'stage' && message.state === 'Preview') warmUp(painter, screen, around());
}

const core = createFakeCore(FIXTURES, send);

const costs: number[] = [];
let lastFrame = 0;
const gaps: number[] = [];

function frame() {
  const nowSec = performance.now() / 1000;
  core.run(nowSec);
  if (changed || isMoving(screen, nowSec)) {
    changed = false;
    const before = performance.now();
    drawScreen(painter, screen, around(), nowSec);
    costs.push(performance.now() - before);
    if (lastFrame) gaps.push(before - lastFrame);
    lastFrame = before;
    if (costs.length % 60 === 0) {
      const last = costs.slice(-60);
      find('#cost').textContent = `${(last.reduce((a, b) => a + b) / 60).toFixed(2)} ms a frame.`;
    }
  } else lastFrame = 0;
  requestAnimationFrame(frame);
}

new ResizeObserver(() => {
  canvas.width = Math.round(canvas.clientWidth * devicePixelRatio);
  canvas.height = Math.round(canvas.clientHeight * devicePixelRatio);
  changed = true;
}).observe(canvas);

// ──── The controls ────

const value = (selector: string) => find<HTMLSelectElement>(selector).value;
const checked = (selector: string) => find<HTMLInputElement>(selector).checked;
const load = () => core.load(value('#song'), Number(value('#players')));
const settings = () => send({
  type: 'settings', noteBarStyle: checked('#white') ? 'White' : 'Black', hideGridLines: !checked('#lines'), reduceEffects: checked('#reduce'),
});
const on = (selector: string, event: string, act: () => void) => find(selector).addEventListener(event, act);

on('#song', 'change', load);
on('#players', 'change', load);
on('#ready', 'click', () => core.go('Preview'));
on('#pause', 'click', core.pause);
on('#stop', 'click', () => core.go('Score'));
on('#idle', 'click', () => core.go('Idle'));
on('#hiding', 'change', () => core.setHiding(value('#hiding') as LyricsHiding));
on('#drop', 'click', core.dropSpeed);
on('#speed', 'change', () => core.setSpeed(Number(value('#speed'))));
for (const box of ['#white', '#lines', '#reduce']) on(box, 'change', settings);
on('#video-on', 'change', () => core.setVideo(checked('#video-on')));
on('#playhead', 'change', () => {
  showPlayhead = checked('#playhead');
  changed = true;
});
on('#sync', 'change', () =>
  send({ type: 'syncTest', running: checked('#sync'), firstClickCoreSec: performance.now() / 1000, latencyMs: 0 }));
on('#full', 'click', () => document.body.classList.add('full'));
canvas.addEventListener('mousemove', event =>
  void (canvas.style.cursor = codeClickAt(screen, canvas.clientWidth, canvas.clientHeight, event.offsetX, event.offsetY) === 'open' ? 'pointer' : ''));
canvas.addEventListener('pointerdown', event => {
  const click = codeClickAt(screen, canvas.clientWidth, canvas.clientHeight, event.offsetX, event.offsetY);
  if (click) core.setCodeFullScreen(click === 'open');
});
addEventListener('keydown', event => {
  if (screen.display.codeFullScreen) {
    event.preventDefault();
    return core.setCodeFullScreen(false);
  }
  if (event.key === 'Escape') document.body.classList.remove('full');
  if (event.key !== ' ' || event.repeat) return;
  event.preventDefault();
  core.pause();
});

settings();
load();
globalThis.demo = { core, screen, costs, gaps, send, load: core.load, settings };
requestAnimationFrame(frame);
