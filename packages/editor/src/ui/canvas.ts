/** The two canvases: the piano roll and the bar with the whole song. Draws only when something changed or moves. */
import { problemsOf } from '@uk/editor-model';
import { scrollRange } from '@uk/editor-model';
import { WORKSHOP_SIZES, barHandle, barMarks, barPlace, cursorOf, drawFrame, playheadBeat, pressOf, tipAt } from '@uk/editor-view';
import type { BarMarks, NoteTip, Press, Theme } from '@uk/editor-view';
import type { Session } from '../session.ts';

export interface CanvasOptions {
  readonly session: Session;
  readonly canvas: HTMLCanvasElement;
  readonly bar: HTMLCanvasElement;
  readonly theme: () => Theme;
  /** After each drawing. */
  readonly onFrame: () => void;
  readonly onTip: (tip: ShownTip | null) => void;
}

export interface ShownTip extends NoteTip {
  readonly x: number;
  readonly y: number;
}

/** A drag this near to the edge goes on scrolling while the pointer rests. */
const EDGE_PX = 48;

/** Returns the function that ends it. */
export function runCanvas({ session, canvas, bar, theme, onFrame, onTip }: CanvasOptions): () => void {
  const roll = canvas.getContext('2d')!;
  const barContext = bar.getContext('2d')!;
  let frame = 0;
  let ratio = 0;
  /** Where the pointer is while it drags. */
  let dragged: Press | null = null;

  const schedule = () => {
    frame ||= requestAnimationFrame(draw);
  };

  function draw(): void {
    frame = 0;
    if (ratio !== devicePixelRatio) fit();
    if (dragged && session.stage.gesture && nearEdge(dragged)) {
      session.pointer.move(dragged);
      schedule();
    }
    session.frame();
    roll.setTransform(ratio, 0, 0, ratio, 0, 0);
    drawFrame(roll, session.scene(theme()));
    canvas.style.cursor = cursorOf(session.stage, session.playback);
    drawBar();
    onFrame();
    if (session.moving) schedule();
  }

  const nearEdge = ({ x }: Press): boolean => x < EDGE_PX || x > session.stage.view.width - EDGE_PX;

  function fit(): void {
    ratio = devicePixelRatio;
    for (const element of [canvas, bar]) {
      const { width, height } = element.parentElement!.getBoundingClientRect();
      element.width = Math.round(width * ratio);
      element.height = Math.round(height * ratio);
      if (element === canvas) session.resize(width, height, WORKSHOP_SIZES);
    }
  }

  // ──── The bar ────

  let marks: BarMarks | null = null;
  let marksOf: readonly unknown[] = [];

  function drawBar(): void {
    const { editor, view } = session.stage;
    const of = [editor.chart, editor.loop, editor.flags, editor.activeSinger, editor.doubts, editor.song.draft, editor.songDurationSec];
    if (!marks || of.some((value, i) => value !== marksOf[i])) marks = barMarks(editor);
    marksOf = of;
    paintBar(barContext, marks, {
      handle: barHandle(view, scrollRange(editor)), playhead: barPlace(playheadBeat(session.stage, session.playback), scrollRange(editor)),
    }, theme(), ratio);
  }

  // ──── The pointer ────

  const press = (event: MouseEvent): Press => pressOf(event, canvas.getBoundingClientRect());
  let problems: ReturnType<typeof problemsOf> = [];
  let problemsFrom: readonly unknown[] = [];
  let tipKey = '';

  function showTip(point: Press | null): void {
    const { editor } = session.stage;
    const from = [editor.chart, editor.doubts, editor.song.draft];
    if (from.some((value, i) => value !== problemsFrom[i])) problems = problemsOf(editor);
    problemsFrom = from;
    const tip = point && tipAt(session.stage, problems);
    const key = tip ? `${tip.note.id} ${tip.problems.join()} ${tip.doubts.map(d => d.kind).join()} ${tip.joined}` : '';
    if (key === tipKey) return;
    tipKey = key;
    onTip(tip && point ? { ...tip, x: point.x, y: point.y } : null);
  }

  const events = new AbortController();
  const on = <K extends keyof HTMLElementEventMap>(
    element: HTMLElement, name: K, listener: (event: HTMLElementEventMap[K]) => void,
  ) => element.addEventListener(name, listener, { signal: events.signal, passive: false });

  on(canvas, 'pointerdown', event => {
    canvas.focus({ preventScroll: true });
    if (event.button === 0) canvas.setPointerCapture(event.pointerId);
    dragged = press(event);
    showTip(null);
    session.pointer.down(dragged);
  });
  on(canvas, 'pointermove', event => {
    const at = press(event);
    dragged = session.stage.gesture ? at : null;
    session.pointer.move(at);
    showTip(at);
  });
  on(canvas, 'pointerup', event => {
    dragged = null;
    session.pointer.up(press(event));
  });
  on(canvas, 'pointercancel', () => {
    dragged = null;
    session.pointer.cancel();
  });
  on(canvas, 'pointerleave', () => {
    session.pointer.leave();
    showTip(null);
  });
  on(canvas, 'dblclick', event => session.pointer.twice(press(event)));
  on(canvas, 'contextmenu', event => {
    event.preventDefault();
    showTip(null);
    session.pointer.menu(press(event));
  });
  on(canvas, 'wheel', event => {
    event.preventDefault();
    const { deltaX, deltaY, shiftKey, ctrlKey, metaKey } = event;
    session.pointer.wheel({ ...press(event), deltaX, deltaY, shift: shiftKey, mod: ctrlKey || metaKey });
  });

  const toBar = (event: PointerEvent) => {
    const { left, width } = bar.getBoundingClientRect();
    session.scrollToBar((event.clientX - left) / width);
  };
  on(bar, 'pointerdown', event => {
    bar.setPointerCapture(event.pointerId);
    toBar(event);
  });
  on(bar, 'pointermove', event => {
    if (bar.hasPointerCapture(event.pointerId)) toBar(event);
  });

  const resized = new ResizeObserver(() => {
    fit();
    // At once: the canvas is empty after its size changed
    cancelAnimationFrame(frame);
    draw();
  });
  resized.observe(canvas.parentElement!);
  const palette = new MutationObserver(schedule);
  palette.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'data-work-theme'] });
  const endStage = session.onStage(schedule);
  return () => {
    events.abort();
    resized.disconnect();
    palette.disconnect();
    endStage();
    cancelAnimationFrame(frame);
  };
}

const LANE_PX = 6;

function paintBar(
  context: CanvasRenderingContext2D, marks: BarMarks, { handle, playhead }: { handle: number; playhead: number }, theme: Theme, ratio: number,
): void {
  const [width, height] = [context.canvas.width / ratio, context.canvas.height / ratio];
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);
  const fill = (color: string, from: number, to: number, top: number, high: number) => {
    context.fillStyle = color;
    context.fillRect(from * width, top, Math.max(1.5, (to - from) * width), high);
  };
  const line = (color: string, at: number, wide = 1.5) => {
    context.fillStyle = color;
    context.fillRect(at * width - wide / 2, 0, wide, height);
  };
  if (marks.loop) {
    context.globalAlpha = 0.25;
    fill(theme.playhead.playing, marks.loop.from, marks.loop.to, 0, height);
    context.globalAlpha = 1;
  }
  const top = (height - marks.lanes.length * (LANE_PX + 2)) / 2;
  for (const [i, { singer, stretches }] of marks.lanes.entries()) {
    for (const { from, to } of stretches) fill(theme.singers[singer ?? 1], from, to, top + i * (LANE_PX + 2), LANE_PX);
  }
  for (const { from, to } of marks.cleanup) fill(theme.cleanup.mutedEdge, from, to, 0, 3);
  for (const { at, singer } of marks.breaks) fill(singer ? theme.singers[singer] : theme.lineBreak, at, at, height - 5, 5);
  for (const at of marks.flags) line(theme.flag, at);
  for (const { from, to } of marks.doubts) fill(theme.doubt, from, to, height - 3, 3);
  for (const at of marks.problems) line(theme.problem, at);
  for (const at of [marks.gap, marks.start, marks.end]) if (at !== null) line(theme.gap, at);
  line(theme.playhead.playing, playhead, 2);
  // The handle: the middle of the view
  context.fillStyle = theme.text;
  context.beginPath();
  context.roundRect(Math.min(Math.max(handle * width, 4), width - 4) - 4, 1, 8, height - 2, 4);
  context.fill();
}
