/** The two canvases: the piano roll and the strip with the whole song. Draws only when something changed or moves. */
import { msAt, problemsOf, scrollRange } from '@uk/editor-model';
import {
  WORKSHOP_SIZES, barMarks, barPlace, barWindow, cursorOf, drawBarMarks, drawBarWindow, drawFrame, formatTime, middleBeat, playheadBeat, pressOf, tipAt,
} from '@uk/editor-view';
import type { BarPart, NoteTip, Press, Theme } from '@uk/editor-view';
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

  // ──── The strip ────

  /** What only changes with the chart, its sound, the colours or the size. */
  const marked = document.createElement('canvas');
  const markedContext = marked.getContext('2d')!;
  let markedFrom: readonly unknown[] = [];

  function drawBar(): void {
    const { editor, view } = session.stage;
    const range = scrollRange(editor);
    const colors = theme();
    const size = { width: bar.width / ratio, height: bar.height / ratio };
    if (!size.width || !size.height) return;
    const { peaks } = session;
    const from = [
      editor.chart, editor.loop, editor.range, editor.flags, editor.activeSinger, editor.doubts, editor.song.draft, editor.songDurationSec, peaks, colors,
      bar.width, bar.height,
    ];
    if (from.some((value, i) => value !== markedFrom[i])) {
      markedFrom = from;
      [marked.width, marked.height] = [bar.width, bar.height];
      markedContext.setTransform(ratio, 0, 0, ratio, 0, 0);
      const sound = peaks && { peaks, edited: session.state.has.has('vocals') && session.state.vocalSource === 'edited', fromMs: msAt(editor, range.from), toMs: msAt(editor, range.to) };
      drawBarMarks(markedContext, size, barMarks(editor), sound, colors);
    }
    barContext.setTransform(1, 0, 0, 1, 0, 0);
    barContext.clearRect(0, 0, bar.width, bar.height);
    barContext.drawImage(marked, 0, 0);
    barContext.setTransform(ratio, 0, 0, ratio, 0, 0);
    drawBarWindow(barContext, size, barWindow(view, range, size.width), barPlace(playheadBeat(session.stage, session.playback), range), colors);
    const middle = Math.round(barPlace(middleBeat(view), range) * 100);
    if (middle !== shownMiddle) {
      shownMiddle = middle;
      bar.setAttribute('aria-valuenow', `${Math.min(100, Math.max(0, middle))}`);
      bar.setAttribute('aria-valuetext', formatTime(Math.max(0, msAt(editor, middleBeat(view))) / 1000));
    }
  }
  let shownMiddle = NaN;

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

  const CURSORS: Readonly<Record<BarPart, string>> = { left: 'ew-resize', right: 'ew-resize', window: 'grab', outside: 'pointer' };
  const onBar = (event: PointerEvent): [x: number, width: number] => {
    const { left, width } = bar.getBoundingClientRect();
    return [event.clientX - left, width];
  };
  on(bar, 'pointerdown', event => {
    if (event.button !== 0) return;
    bar.setPointerCapture(event.pointerId);
    session.strip.down(...onBar(event));
  });
  on(bar, 'pointermove', event => {
    const [x, width] = onBar(event);
    session.strip.move(x);
    const dragged = session.strip.dragged();
    bar.style.cursor = dragged === 'window' ? 'grabbing' : CURSORS[dragged ?? session.strip.partAt(x, width)];
  });
  on(bar, 'pointerup', () => session.strip.up());
  on(bar, 'pointercancel', () => session.strip.cancel());
  // The mouse leaves the keyboard with the notes
  on(bar, 'mousedown', event => event.preventDefault());
  on(bar, 'keydown', event => {
    const { key, shiftKey, ctrlKey, metaKey, altKey } = event;
    if (ctrlKey || metaKey || altKey) return;
    const screens = { ArrowLeft: -0.1, ArrowRight: 0.1, PageUp: -1, PageDown: 1, Home: -Infinity, End: Infinity }[key];
    if (screens !== undefined) session.strip.scroll(shiftKey ? Math.sign(screens) : screens);
    else if (key === 'ArrowUp' || key === 'ArrowDown') session.run({ do: key === 'ArrowUp' ? 'zoomIn' : 'zoomOut' });
    else return;
    event.preventDefault();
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
