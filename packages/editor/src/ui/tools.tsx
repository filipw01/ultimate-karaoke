/** What the pointer does on the notes: select and drag, or split; and whether what is dragged snaps. */
import { useEditor } from './context.ts';
import { Tool } from './controls.tsx';

export function EditTools() {
  const { session, state, t } = useEditor();
  return (
    <div class="uke-group uke-edit-tools">
      <Tool name={t('editor.tool_select')} icon="select" keys="A" on={state().tool === 'select'} onClick={() => session.useTool('select')} />
      <Tool name={t('editor.tool_blade')} icon="blade" keys="B" on={state().tool === 'blade'} onClick={() => session.useTool('blade')} />
      <Tool
        name={t('editor.snapping')} label={<span class="uke-caption">{t('editor.snap')}</span>} icon="snap" keys="N" on={state().snapping}
        onClick={() => session.toggleSnapping()}
      />
    </div>
  );
}
