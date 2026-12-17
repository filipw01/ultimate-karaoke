/** A YouTube video before it is chosen. The app plays it; the page is see-through where its picture is. */
import { Show, createSignal, onSettled } from 'solid-js';
import type { VideoPreview, VideoPreviewView } from '../host.ts';
import { useEditor } from './context.ts';
import { Tool } from './controls.tsx';

export const minutes = (seconds: number) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`;

/** Then it says that it may take longer. */
const SLOW_MS = 6000;
/** How often the time is drawn. It comes from the app's clock. */
const DRAW_EVERY_MS = 100;
const LOADING: VideoPreviewView = { state: 'loading', error: null, lengthSec: 0 };

export interface Previewed {
  readonly id: string;
  readonly title: string;
}

/** For one video: another one is another component. */
export function VideoPreviewer(props: { video: Previewed; close: () => void }) {
  const { session, videoPreview, t } = useEditor();
  const [view, setView] = createSignal(LOADING);
  const [slow, setSlow] = createSignal(false);
  const [positionSec, setPositionSec] = createSignal(0);
  /** Held at the time's knob: it stays under the pointer. */
  let dragged = false;
  let box!: HTMLDivElement;
  let playing: VideoPreview | null = null;
  let slowTimer = 0;

  const start = () => {
    playing?.stop();
    setView(LOADING);
    setSlow(false);
    clearTimeout(slowTimer);
    slowTimer = window.setTimeout(() => setSlow(true), SLOW_MS);
    if (session.state.playing) session.togglePlayback();
    let isOver = false;
    const started = videoPreview!.start(props.video.id, box, next => !isOver && setView(() => next));
    playing = {
      ...started, positionSec: () => started.positionSec(), toggle: () => started.toggle(), seek: sec => started.seek(sec),
      stop() {
        isOver = true;
        started.stop();
      },
    };
  };
  onSettled(() => {
    start();
    const timer = setInterval(() => {
      if (!dragged && playing) setPositionSec(playing.positionSec());
    }, DRAW_EVERY_MS);
    return () => {
      clearInterval(timer);
      clearTimeout(slowTimer);
      playing?.stop();
      playing = null;
    };
  });

  const isReady = () => view().state !== 'loading' && view().state !== 'failed';
  /** The app has opened what is below the window only now. */
  const hasPicture = () => view().state === 'playing' || view().state === 'paused';
  return (
    <section class="uke-previewer" aria-label={`${t('editor.video_preview')}: ${props.video.title}`}>
      <div class={['uke-video', { open: hasPicture() }]} ref={el => (box = el)}>
        <Show when={view().state === 'loading'}>
          <p role="status">{t(slow() ? 'editor.video_preview_slow' : 'editor.video_preview_loading')}</p>
        </Show>
        <Show when={view().state === 'failed'}>
          <p role="alert">{view().error ?? t('editor.video_preview_failed')}</p>
          <button type="button" class="button" onClick={start}>{t('editor.try_again')}</button>
        </Show>
      </div>
      <div class="uke-controls">
        <div class="uke-inline">
          <Tool
            name={t(view().state === 'playing' ? 'editor.pause' : 'editor.play')} icon={view().state === 'playing' ? 'pause' : 'play'} disabled={!isReady()}
            onClick={() => isReady() && playing?.toggle()}
          />
          <span class="small uke-time">{minutes(positionSec())}</span>
          <input
            type="range" aria-label={t('editor.video_position')} min={0} max={Math.max(1, view().lengthSec)} step={1} value={positionSec()}
            disabled={!isReady() || !view().lengthSec}
            onInput={event => {
              dragged = true;
              setPositionSec(event.currentTarget.valueAsNumber);
            }}
            onChange={event => {
              dragged = false;
              playing?.seek(event.currentTarget.valueAsNumber);
            }}
          />
          <span class="small uke-time">{view().lengthSec ? minutes(view().lengthSec) : ''}</span>
          <Tool name={t('editor.video_preview_close')} icon="close" onClick={() => props.close()} />
        </div>
        <p class="small muted ellipsis">{props.video.title}</p>
      </div>
    </section>
  );
}
