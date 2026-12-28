import { For, Show, createEffect, createSignal, onSettled } from 'solid-js';
import { squareSize } from '../songbook.ts';
import type { Page } from '../texts.ts';

/** The rows of the code's squares, true for a dark one, with the white edge. */
type Squares = readonly (readonly boolean[])[];

/**
 * The same in both looks: the game view's `CODE_LIGHT` and `CODE_DARK`. One pixel per square, made larger by a whole
 * number of the screen's pixels.
 */
export function QrCode(props: { qr: Squares; name: string; size: number }) {
  let canvas!: HTMLCanvasElement;
  const [pixelRatio, setPixelRatio] = createSignal(devicePixelRatio);
  onSettled(() => {
    // Also when the window comes to another screen
    const look = () => setPixelRatio(devicePixelRatio);
    window.addEventListener('resize', look);
    return () => window.removeEventListener('resize', look);
  });
  createEffect(() => props.qr, qr => {
    canvas.width = canvas.height = qr.length;
    const ctx = canvas.getContext('2d')!;
    ctx.fillStyle = '#b9a5e0';
    ctx.fillRect(0, 0, qr.length, qr.length);
    ctx.fillStyle = '#1a1020';
    qr.forEach((row, y) => row.forEach((isDark, x) => isDark && ctx.fillRect(x, y, 1, 1)));
  });
  const side = () => `${squareSize(props.qr.length, props.size, pixelRatio()) * props.qr.length}px`;
  return <canvas class="ukd-qr" role="img" aria-label={props.name} ref={el => (canvas = el)} style={{ width: side(), height: side() }} />;
}

export interface FullScreenCodeProps {
  readonly page: Page;
  readonly qr: Squares;
  readonly url: string;
  readonly pin: string | null;
  readonly close: () => void;
  /** Where the focus goes back to, if the screen was drawn anew meanwhile and what opened this is gone. */
  readonly back?: () => HTMLElement | null;
}

/** The card's edge around the code, on each side (style.css). */
const CARD_EDGE = 24;

/**
 * The code over the whole window, the game included. The address and the PIN are for phones that cannot
 * scan. A click or any key closes it and does nothing else, and the focus goes back to where it was opened.
 */
export function FullScreenCode(props: FullScreenCodeProps) {
  let room!: HTMLDivElement;
  const [size, setSize] = createSignal(0);
  // Closed by a song or the songbook, nothing is taken back: somebody else has the focus then
  let byHand = false;
  const close = () => {
    byHand = true;
    props.close();
  };
  onSettled(() => {
    const before = document.activeElement;
    const sizes = new ResizeObserver(() => setSize(Math.min(room.clientWidth, room.clientHeight) - 2 * CARD_EDGE));
    sizes.observe(room);
    const onKey = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      // Not the key that opened it, still held
      if (!event.repeat) close();
    };
    window.addEventListener('keydown', onKey, true);
    return () => {
      sizes.disconnect();
      window.removeEventListener('keydown', onKey, true);
      if (!byHand) return;
      const to = before instanceof HTMLElement && before.isConnected ? before : props.back?.();
      to?.focus({ preventScroll: true });
    };
  });
  const lines = () => [props.url, ...(props.pin ? [props.page.t('display.pin', props.pin)] : [])];
  return (
    <div
      class="ukd-full-code" role="dialog" aria-modal="true" aria-label={props.url}
      onPointerDown={event => {
        event.preventDefault();
        close();
      }}
    >
      <p class="ukd-full-code-what">{props.page.t('display.qr_scan')}</p>
      <div class="ukd-full-code-room" ref={el => (room = el)}>
        <Show when={size() > 0}>
          <div class="ukd-full-code-card"><QrCode qr={props.qr} name={props.url} size={size()} /></div>
        </Show>
      </div>
      <For each={lines()} keyed={false}>{line => <p class="ukd-full-code-line">{line()}</p>}</For>
    </div>
  );
}
