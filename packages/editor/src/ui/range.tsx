import { msAt } from '@uk/editor-model';
import { formatTime } from '@uk/editor-view';
import { Show, createMemo } from 'solid-js';
import { useEditor } from './context.ts';
import { Tool } from './controls.tsx';

/** What I and O have marked, or the loop, in the line below the notes: from when to when, and a way to be rid of it. */
export function RangeChip() {
  const { session, state, t } = useEditor();
  const shown = createMemo(() => {
    const { editor } = state();
    const { loop, range } = editor;
    if (!loop && !range) return null;
    const time = (beat: number | null) => (beat === null ? '…' : formatTime(Math.max(0, msAt(editor, beat)) / 1000));
    return loop ? { text: `${time(loop.startBeat)} – ${time(loop.endBeat)}`, loops: true }
      : { text: `${time(range!.inBeat)} – ${time(range!.outBeat)}`, loops: false };
  });
  return (
    <Show when={shown()}>
      {one => (
        <span class={['uke-chip', 'small', 'uke-range', { on: one().loops }]}>
          {t(one().loops ? 'editor.range_loops' : 'editor.range', one().text)}
          <Tool name={t('editor.loop')} icon="loop" keys="R" on={one().loops} onClick={() => session.run({ do: 'toggleLoop' })} />
          <Tool name={t('editor.range_clear')} icon="close" keys="Alt+X" onClick={() => session.run({ do: 'clearLoop' })} />
        </span>
      )}
    </Show>
  );
}
