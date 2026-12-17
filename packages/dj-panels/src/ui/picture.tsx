/** What lies in a player's picture: the place of its video, and the line to seek on. */
import { createEffect, onSettled, untrack } from 'solid-js';
import type { Times } from '../player.ts';
import { usePage } from './context.ts';

/** The page is open here; the core's picture lies under it. */
export function VideoBox(props: { tell: ((box: HTMLElement | null) => void) | undefined }) {
  let box!: HTMLDivElement;
  onSettled(() => {
    props.tell?.(box);
    return () => props.tell?.(null);
  });
  return <div class="ukd-video" ref={el => (box = el)} />;
}

/** How often elapsed and remaining are drawn. The time itself is the core's clock. */
const DRAW_EVERY_MS = 100;

/**
 * Elapsed, remaining and the line at the bottom, drawn past the reactive state. The line is dragged or pressed to go somewhere else; the jump
 * comes when it is let go, so that a stream does not get one for every pixel.
 */
export function Progress(props: {
  /** Now. What changes them otherwise than time makes them drawn at once. */
  times: () => Times | null;
  tip: string;
  /** What was sung must not come round again. */
  onlyForward?: boolean;
  canSeek: boolean;
  seek: (fraction: number) => void;
}) {
  const { tip } = usePage();
  let elapsed!: HTMLSpanElement;
  let remaining!: HTMLSpanElement;
  let strip!: HTMLDivElement;
  let dragged: number | null = null;

  const show = (times: Times | null) => {
    if (!times) return;
    if (elapsed.textContent !== times.elapsed) elapsed.textContent = times.elapsed;
    if (remaining.textContent !== times.remaining) remaining.textContent = times.remaining;
    const at = dragged === null ? times.fraction : props.onlyForward ? Math.max(times.fraction, dragged) : dragged;
    strip.style.setProperty('--at', String(at));
  };
  const draw = () => untrack(() => show(props.times()));
  createEffect(() => props.times(), () => draw());
  onSettled(() => {
    const timer = setInterval(draw, DRAW_EVERY_MS);
    return () => clearInterval(timer);
  });

  const at = (event: PointerEvent): number => {
    const { left, width } = strip.getBoundingClientRect();
    return width > 0 ? Math.min(1, Math.max(0, (event.clientX - left) / width)) : 0;
  };
  const follow = (to: number | null) => {
    dragged = to;
    strip.classList.toggle('dragged', to !== null);
    draw();
  };
  return (
    <div class="ukd-progress">
      <div class="ukd-times">
        <span ref={el => (elapsed = el)} />
        <span ref={el => (remaining = el)} />
      </div>
      <div
        class="ukd-strip" title={tip(props.tip)} ref={el => (strip = el)}
        onPointerDown={event => {
          if (event.button !== 0 || !props.canSeek) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          follow(at(event));
        }}
        onPointerMove={event => dragged !== null && follow(at(event))}
        onPointerUp={event => {
          if (dragged !== null) props.seek(at(event));
        }}
        onLostPointerCapture={() => follow(null)}
      >
        <div><div /></div>
      </div>
    </div>
  );
}

/** Over a picture that is on its way. */
export function Spinner(props: { name: string }) {
  return <span class="ukd-spinner" role="status" aria-label={props.name} />;
}
