import { createSignal, onSettled } from 'solid-js';
import { useEditor } from './context.ts';
import { Slider, Tool } from './controls.tsx';

/** How much of the song is on the screen: all of it and back, one line, close up, or anything between. */
export function Zoom() {
  const { session, t, onFrame } = useEditor();
  const [place, setPlace] = createSignal(session.zoomPlace);
  const [whole, setWhole] = createSignal(session.seesWhole);
  // It changes with the canvas's width too
  onSettled(() => onFrame(() => {
    setPlace(session.zoomPlace);
    setWhole(session.seesWhole);
  }));
  return (
    <div class="uke-group uke-zoom" role="group" aria-label={t('editor.zoom')}>
      <Tool name={t('editor.zoom_whole_hint')} label={t('editor.zoom_whole')} keys="Shift+Z" on={whole()} onClick={() => session.zoomWhole()} />
      <Tool name={t('editor.zoom_line_hint')} label={t('editor.zoom_line')} onClick={() => session.zoomToLine()} />
      <Tool name={t('editor.zoom_close_hint')} label={t('editor.zoom_close')} onClick={() => session.zoomClose()} />
      <Slider name={t('editor.zoom')} min={0} max={1} step={0.005} value={place()} onInput={value => session.setZoomPlace(value)} />
    </div>
  );
}
