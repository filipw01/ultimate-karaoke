/** The piano roll without an app: a fixture chart, a made-up voice and a playhead that only pretends to play. */
import { chartProblems, isNote } from '@uk/chart';
import {
  endOf, keyName, lookUpKey, openChart, runKey, scrollRange, togglePick,
} from '@uk/editor-model';
import type { EditorState, PickMode } from '@uk/editor-model';
import {
  DEFAULT_THEME, WAVEFORM, ZOOM_SLIDER, arrange, arrangedFor, barHandle, barMarks, barPlace, cancelGesture, createStage,
  createViewport, cursorOf, doubleClick, drawFrame, follow, keyContext, openMenu, playheadBeat, pointerDown, pointerLeave,
  pointerMove, pointerUp, pressOf, scrollToBar, settle, showPlayhead, showSelection, tipAt, wheel, zoomTo,
} from '../src/index.ts';
import type { Arranged, Peaks, PitchTrack, Playback, Press, Reaction, Scene, Stage, Viewport } from '../src/index.ts';

declare global {
  /** Put in by build.ts. */
  var FIXTURES: Record<string, string>;
}

// ──── A song made up from a fixture ────

const PEAKS_PER_SECOND = 750;
const VOICE_STEP_MS = 25;

/** The chart's lines again and again, so there is something to scroll; pitches counted from C4 become MIDI numbers. */
function song(text: string, times: number, every: number): string {
  const sections = text.trimEnd().replace(/\nE$/, '').split(/\n(?=P\d$)/m);
  return `${sections.map(section => {
    const lines = section.split('\n');
    const isLine = (line: string) => /^[:*FRG-] ?\d/.test(line);
    const body = lines.filter(isLine);
    const shifted = (by: number) => body.map(line => line.replace(/^(.) (\d+)(?: (\d+) (\d+))?/, (_, type, start, length, pitch) =>
      `${type} ${+start + by}${length ? ` ${length} ${+pitch < 30 ? +pitch + 60 : pitch}` : ''}`));
    return [...lines.filter(line => !isLine(line)), ...Array.from({ length: times }, (_, i) => shifted(i * every)).flat()].join('\n');
  }).join('\n')}\nE`;
}

function open(name: string): EditorState {
  const text = song(FIXTURES[name]!, 12, 40);
  const header = (key: string) => parseFloat(new RegExp(`^#${key}:(.*)$`, 'm').exec(text)?.[1] ?? '0');
  return openChart({
    ultrastar_content: text, bpm: header('BPM'), gap_ms: header('GAP'), audio_duration: 30,
    cleanup_segments: [{ start_ms: 200, end_ms: 800 }],
  }, { flags: JSON.stringify({ flags: [{ timeMs: 1100 }] }) });
}

/** Loud while somebody sings. */
function madeUpPeaks({ chart, songDurationSec }: EditorState): Peaks {
  const values = new Float32Array(songDurationSec * PEAKS_PER_SECOND);
  for (const note of chart.notes.filter(isNote)) {
    const at = (beat: number) => Math.round((chart.gapMs / 1000 + beat * 15 / chart.bpm) * PEAKS_PER_SECOND);
    const [from, to] = [at(note.startBeat), at(endOf(note))];
    for (let i = from; i < to; i++) {
      const place = (i - from) / (to - from);
      values[i] = Math.min(1, place * 8, (1 - place) * 3) * (0.55 + 0.3 * Math.abs(Math.sin(i * 0.9)) + 0.1 * Math.sin(i / 40));
    }
  }
  return { values, perSecond: PEAKS_PER_SECOND };
}

/** On the notes with a vibrato, now and then beside them. */
function madeUpVoice({ chart }: EditorState): PitchTrack {
  const timesMs: number[] = [];
  const pitches: number[] = [];
  for (const [i, note] of chart.notes.filter(isNote).entries()) {
    const from = chart.gapMs + note.startBeat * 15000 / chart.bpm;
    for (let ms = from; ms < from + note.duration * 15000 / chart.bpm - 20; ms += VOICE_STEP_MS) {
      if (ms <= (timesMs.at(-1) ?? -1)) continue;
      timesMs.push(ms);
      pitches.push(note.pitch + 0.6 * Math.sin(ms / 40) + (i % 5 === 4 ? 3 : 0));
    }
  }
  return { timesMs, pitches, stepMs: VOICE_STEP_MS };
}

// ──── The page ────

const find = <E extends HTMLElement>(selector: string) => document.querySelector<E>(selector)!;
const canvas = find<HTMLCanvasElement>('canvas');
const roll = find('#roll');
const bar = find('#bar');
const told = find('#told');
const ctx = canvas.getContext('2d')!;

const shown = { metronome: false, pitchLine: true, voice: false, mic: false, steady: false };
const picks: PickMode[] = ['gap', 'start', 'end', 'downbeat'];

let stage: Stage;
let playback: Playback = { playheadMs: 2400, playing: false, metronome: false };
let peaks: Peaks;
let voice: PitchTrack;
let arranged: Arranged;

function openSong(name: string): void {
  const editor = open(name);
  stage = createStage(editor, createViewport(editor, roll.clientWidth, roll.clientHeight));
  arranged = arrange(editor);
  [peaks, voice] = [madeUpPeaks(editor), madeUpVoice(editor)];
  draw();
}

function draw(): void {
  const { editor, view } = stage;
  if (!arrangedFor(arranged, editor)) arranged = arrange(editor);
  const scene: Scene = {
    ...stage, ...playback, metronome: shown.metronome, theme: DEFAULT_THEME, arranged, peaks,
    pitchLine: shown.pitchLine ? voice : null, voice: shown.voice ? voice : null, mic: shown.mic ? voice : null,
    hollow: shown.voice || shown.mic,
  };
  ctx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
  drawFrame(ctx, scene);
  canvas.style.cursor = cursorOf(stage, playback);
  drawBar();
  find<HTMLInputElement>('#zoom').value = `${view.zoom}`;
  for (const button of document.querySelectorAll<HTMLButtonElement>('#switches button')) {
    const name = button.textContent!;
    button.ariaPressed = `${name === 'align' ? editor.aligning : name === editor.pickMode || shown[name as keyof typeof shown] === true}`;
  }
}

function drawBar(): void {
  const { editor, view } = stage;
  const range = scrollRange(editor);
  const marks = barMarks(editor);
  const piece = (from: number, to: number, top: number, height: number, color: string) =>
    `<i style="left:${from * 100}%;width:max(2px,${(to - from) * 100}%);top:${top}px;height:${height}px;background:${color}"></i>`;
  const theme = DEFAULT_THEME;
  bar.innerHTML = [
    ...marks.lanes.flatMap(({ singer, stretches }, i) =>
      stretches.map(s => piece(s.from, s.to, 8 + i * 8, 6, theme.singers[singer ?? 1]))),
    ...(marks.loop ? [piece(marks.loop.from, marks.loop.to, 0, 30, '#42a5f544')] : []),
    ...marks.cleanup.map(s => piece(s.from, s.to, 0, 4, theme.cleanup.mutedEdge)),
    ...marks.breaks.map(b => piece(b.at, b.at, 24, 6, b.singer ? theme.singers[b.singer] : theme.lineBreak)),
    ...marks.flags.map(at => piece(at, at, 0, 30, theme.flag)),
    ...marks.problems.map(at => piece(at, at, 0, 30, theme.problem)),
    piece(marks.gap, marks.gap, 0, 30, theme.gap),
    piece(barPlace(playheadBeat(stage, playback), range), barPlace(playheadBeat(stage, playback), range), 0, 30, theme.playhead.playing),
    piece(barHandle(view, range), barHandle(view, range), 0, 30, '#ffffff'),
  ].join('');
}

/** What an app would do with the sound and the menu. */
function react({ stage: next, effects }: Reaction): void {
  stage = next;
  for (const effect of effects) {
    if (effect.do === 'seek' || effect.do === 'scrub') playback = { ...playback, playheadMs: effect.ms };
    told.textContent = effect.do === 'openMenu' ? `Menu for: ${JSON.stringify(effect.target)}` : JSON.stringify(effect);
  }
  draw();
}

// ──── Pointer, wheel, keys ────

const press = (event: MouseEvent): Press => pressOf(event, canvas.getBoundingClientRect());

canvas.addEventListener('pointerdown', event => {
  canvas.setPointerCapture(event.pointerId);
  react(pointerDown(stage, playback, press(event), shown.voice ? voice : null));
});
canvas.addEventListener('pointermove', event => {
  react(pointerMove(stage, press(event)));
  const tip = tipAt(stage, chartProblems(stage.editor.chart.notes).list);
  canvas.title = tip ? [...tip.problems, ...(tip.joined ? ['no space after this syllable'] : [])].join(', ') : '';
});
canvas.addEventListener('pointerup', event => react(pointerUp(stage, press(event))));
canvas.addEventListener('pointercancel', () => react(cancelGesture(stage)));
canvas.addEventListener('pointerleave', () => react({ stage: pointerLeave(stage), effects: [] }));
canvas.addEventListener('dblclick', event => react({ stage: doubleClick(stage, playback, press(event)), effects: [] }));
canvas.addEventListener('contextmenu', event => {
  event.preventDefault();
  react(openMenu(stage, playback, press(event), shown.voice ? voice : null));
});
canvas.addEventListener('wheel', event => {
  event.preventDefault();
  const { deltaX, deltaY, shiftKey: shift } = event;
  react({ stage: wheel(stage, { ...press(event), deltaX, deltaY, shift }), effects: [] });
}, { passive: false });

const toBar = (event: PointerEvent) => {
  const { left, width } = bar.getBoundingClientRect();
  setView(scrollToBar(stage.view, (event.clientX - left) / width, scrollRange(stage.editor)));
};
bar.addEventListener('pointerdown', event => {
  bar.setPointerCapture(event.pointerId);
  toBar(event);
});
bar.addEventListener('pointermove', event => {
  if (bar.hasPointerCapture(event.pointerId)) toBar(event);
});

function setView(view: Viewport): void {
  stage = { ...stage, view };
  draw();
}

/** A command that isn't the pointer's. */
function run(editor: EditorState, end?: 'left' | 'right'): void {
  if (editor === stage.editor) return;
  const view = settle(stage.view, stage.editor, editor);
  stage = { ...stage, editor, view: showSelection(view, editor, end) };
  told.textContent = editor.notice ? JSON.stringify(editor.notice) : '';
  draw();
}

addEventListener('keydown', event => {
  if (event.target instanceof HTMLSelectElement) return;
  const name = keyName(event);
  if (stage.gesture) {
    if (name === 'Escape') react(cancelGesture(stage));
    return;
  }
  const command = lookUpKey(stage.editor, name, { playing: playback.playing });
  if (!command) return;
  event.preventDefault();
  const next = runKey(stage.editor, command, keyContext(stage, playback));
  if (next) run(next, command.do === 'resize' ? command.edge : undefined);
  else if (command.do === 'togglePlayback' && !event.repeat) togglePlay();
  else if (command.do === 'seek' || command.do === 'step') {
    const byMs = command.do === 'seek' ? command.seconds * 1000 : command.beats * 15_000 / stage.editor.chart.bpm;
    playback = { ...playback, playheadMs: Math.max(0, playback.playheadMs + byMs) };
    setView(showPlayhead(stage.view, playheadBeat(stage, playback), scrollRange(stage.editor)));
  } else told.textContent = `The app's: ${command.do}`;
});

// ──── The playhead that pretends to play (an app gets it from the core) ────

function togglePlay(): void {
  playback = { ...playback, playing: !playback.playing };
  const startedAt = performance.now() - playback.playheadMs;
  const frame = (now: number) => {
    if (!playback.playing) return;
    const { songDurationSec } = stage.editor;
    playback = { ...playback, playheadMs: Math.min(now - startedAt, songDurationSec * 1000) };
    if (playback.playheadMs === songDurationSec * 1000) playback = { ...playback, playing: false };
    const { editor, view } = stage;
    const mode = shown.steady ? 'steady' : 'page';
    setView(follow(view, playheadBeat(stage, playback), mode, scrollRange(editor), editor.loop));
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
  draw();
}

// ──── Controls ────

const button = (label: string, click: () => void): void => {
  const element = document.createElement('button');
  element.textContent = label;
  element.addEventListener('click', () => {
    click();
    element.blur();
    draw();
  });
  find('#switches').append(element, ' ');
};
for (const name of Object.keys(shown) as (keyof typeof shown)[]) {
  button(name, () => {
    shown[name] = !shown[name];
    playback = { ...playback, metronome: shown.metronome };
  });
}
for (const mode of picks) button(mode, () => run(togglePick(stage.editor, mode)));

find('#play').addEventListener('click', event => {
  (event.target as HTMLElement).blur();
  togglePlay();
});

const zoom = find<HTMLInputElement>('#zoom');
Object.assign(zoom, ZOOM_SLIDER);
zoom.addEventListener('input', () => setView(zoomTo(stage.view, +zoom.value, scrollRange(stage.editor))));
const waveform = find<HTMLInputElement>('#waveform');
Object.assign(waveform, { min: 30, max: WAVEFORM.max, step: WAVEFORM.step, value: WAVEFORM.start });
waveform.addEventListener('input', () => setView({ ...stage.view, waveform: +waveform.value < WAVEFORM.min ? 0 : +waveform.value }));

const chart = find<HTMLSelectElement>('#chart');
chart.append(...Object.keys(FIXTURES).map(name => new Option(name)));
chart.addEventListener('change', () => openSong(chart.value));
openSong(chart.value);

new ResizeObserver(() => {
  const { clientWidth: width, clientHeight: height } = roll;
  canvas.style.width = `${width}px`;
  canvas.style.height = `${height}px`;
  canvas.width = Math.round(width * devicePixelRatio);
  canvas.height = Math.round(height * devicePixelRatio);
  setView({ ...stage.view, width, height });
}).observe(roll);
