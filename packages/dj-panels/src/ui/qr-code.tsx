import { For, Show, createEffect, createSignal, onSettled } from 'solid-js';
import { squareSize } from '../songbook.ts';
import type { Page } from '../texts.ts';

/** The rows of the code's squares, true for a dark one, with the white edge. */
type Squares = readonly (readonly boolean[])[];

/** Black on white in both looks. One pixel per square, made larger by a whole number of the screen's pixels. */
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
    ctx.fillStyle = '#fff';
    ctx.fillRect(0, 0, qr.length, qr.length);
    ctx.fillStyle = '#000';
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
}

/**
 * The code over the DJ's whole window, the game included, when there is no display for it. The address and the PIN are for phones that cannot
 * scan. A click or any key closes it and does nothing else.
 */
export function FullScreenCode(props: FullScreenCodeProps) {
  let room!: HTMLDivElement;
  const [size, setSize] = createSignal(0);
  onSettled(() => {
    const sizes = new ResizeObserver(() => setSize(Math.min(room.clientWidth, room.clientHeight)));
    sizes.observe(room);
    const onKey = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      props.close();
    };
    window.addEventListener('keydown', onKey, true);
    return () => {
      sizes.disconnect();
      window.removeEventListener('keydown', onKey, true);
    };
  });
  const lines = () => [props.url, ...(props.pin ? [props.page.t('display.pin', props.pin)] : [])];
  return (
    <div
      class="ukd-full-code" role="dialog" aria-modal="true" aria-label={props.url}
      onPointerDown={event => {
        event.preventDefault();
        props.close();
      }}
    >
      <div class="ukd-full-code-room" ref={el => (room = el)}>
        <Show when={size() > 0}><QrCode qr={props.qr} name={props.url} size={size()} /></Show>
      </div>
      <For each={lines()} keyed={false}>{line => <p class="ukd-full-code-line">{line()}</p>}</For>
      <p class="small">{props.page.t('display.qr_close')}</p>
    </div>
  );
}
