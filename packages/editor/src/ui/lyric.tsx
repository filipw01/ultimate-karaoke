import { isNote } from '@uk/chart';
import { lyricOf } from '@uk/editor-model';
import { beatToX, noteHeight, pitchToY } from '@uk/editor-view';
import { createEffect, createMemo, onSettled } from 'solid-js';
import { useEditor } from './context.ts';

/** Narrower there is no room to write. */
const LEAST_PX = 72;
const MARGIN = 2;

/** The field on a note, for its syllable. It stays on the note while the view moves. */
export function LyricField() {
  const { session, state, t, onFrame, focusCanvas } = useEditor();
  let field!: HTMLInputElement;
  const id = createMemo(() => state().writing?.id ?? null);

  const place = () => {
    const { editor, view } = session.stage;
    const note = editor.chart.notes.filter(isNote).find(n => n.id === session.state.writing?.id);
    if (!note) return;
    const height = Math.max(noteHeight(view) + 8, 24);
    const width = Math.max(LEAST_PX, note.duration * view.zoom + 2 * MARGIN);
    const left = Math.max(MARGIN, Math.min(beatToX(view, note.startBeat) - MARGIN, view.width - width - MARGIN));
    const style = `left:${left}px;top:${pitchToY(view, note.pitch) - height / 2}px;width:${width}px;height:${height}px`;
    if (field.getAttribute('style') !== style) field.setAttribute('style', style);
  };
  createEffect(id, now => {
    const note = session.stage.editor.chart.notes.filter(isNote).find(n => n.id === now);
    if (!note) return;
    field.value = lyricOf(note);
    place();
    field.focus({ preventScroll: true });
    field.select();
  });
  onSettled(() => {
    const end = onFrame(place);
    return () => {
      end();
      // Not away from another field that was pressed
      if (!document.activeElement || document.activeElement === document.body || document.activeElement === field) focusCanvas();
    };
  });
  return (
    <input
      ref={el => (field = el)}
      class="uke-lyric"
      type="text"
      autocomplete="off"
      spellcheck={false}
      data-keys="lyric"
      aria-label={t('editor.syllable')}
      onInput={event => session.typeLyric(event.currentTarget.value)}
      onBlur={() => session.endLyric()}
    />
  );
}
