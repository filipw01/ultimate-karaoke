/** The singers' screen without an app. Only here does an animation frame move the time: there is no core. */
import { blurPicture, createPainter, createScreen, drawScreen, isCodeAt, isMoving, receive, warmUp } from '../src/index.ts';
import type { GameMessage, LyricsHiding, Picture, Surroundings } from '../src/index.ts';
import { createFakeCore } from './fake-core.ts';

declare global {
  /** Put in by build.ts. */
  var FIXTURES: Record<string, string>;
  /** English and Polish texts for these screens. */
  var TEXTS: Record<string, Record<string, string>>;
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
  ctx.fillStyle = '#1a1030';
  ctx.fillRect(0, 0, 500, 500);
  for (const [x, y, color] of [[110, 178, '#ff9a3c'], [428, 208, '#c2185b'], [225, 370, '#283593']] as const) {
    const glow = ctx.createRadialGradient(x, y, 0, x, y, 205);
    glow.addColorStop(0, color);
    glow.addColorStop(1, color + '00');
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, 500, 500);
  }
  ctx.globalAlpha = 0.18;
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
  t: key => TEXTS[value('#lang')]![key] ?? `⟦${key}⟧`,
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
const load = () => core.load(value('#song'), Number(value('#players')), value('#mics'));
const settings = () => send({
  type: 'settings', noteBarStyle: 'Black', hideGridLines: !checked('#lines'), reduceEffects: checked('#reduce'),
});
const on = (selector: string, event: string, act: () => void) => find(selector).addEventListener(event, act);

on('#lang', 'change', () => { changed = true; });
on('#result', 'click', core.finish);
on('#song', 'change', load);
on('#players', 'change', load);
on('#mics', 'change', load);
for (const box of ['#hide-notes', '#hide-points']) on(box, 'change', () => core.setBlind(checked('#hide-notes'), checked('#hide-points')));
on('#ready', 'click', () => core.go('Preview'));
on('#pause', 'click', core.pause);
on('#stop', 'click', () => core.go('Score'));
on('#idle', 'click', () => core.go('Idle'));
on('#hiding', 'change', () => core.setHiding(value('#hiding') as LyricsHiding));
on('#drop', 'click', core.dropSpeed);
on('#speed', 'change', () => core.setSpeed(Number(value('#speed'))));
for (const box of ['#lines', '#reduce']) on(box, 'change', settings);
on('#video-on', 'change', () => core.setVideo(checked('#video-on')));
on('#playhead', 'change', () => {
  showPlayhead = checked('#playhead');
  changed = true;
});
on('#sync', 'change', () =>
  send({ type: 'syncTest', running: checked('#sync'), firstClickCoreSec: performance.now() / 1000, latencyMs: 0 }));
on('#full', 'click', () => document.body.classList.add('full'));
canvas.addEventListener('mousemove', event =>
  void (canvas.style.cursor = isCodeAt(screen, canvas.clientWidth, canvas.clientHeight, event.offsetX, event.offsetY) ? 'pointer' : ''));
addEventListener('keydown', event => {
  if (event.key === 'Escape') document.body.classList.remove('full');
  if (event.key !== ' ' || event.repeat) return;
  event.preventDefault();
  core.pause();
});

settings();
load();
globalThis.demo = { core, screen, costs, gaps, send, load: core.load, settings };
requestAnimationFrame(frame);
