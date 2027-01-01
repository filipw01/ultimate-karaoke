/** The menu at the end of the song's row: what is rarely needed. */
import { isDuetChart } from '@uk/chart';
import type { EditorToolId } from '@uk/chart';
import { WAVEFORM } from '@uk/editor-view';
import { Show, createMemo } from 'solid-js';
import { keyLabel } from '../help.ts';
import { isToolShown } from '../tools.ts';
import { useEditor } from './context.ts';
import { Slider } from './controls.tsx';
import { Icon } from './icon.tsx';
import type { IconName } from './icon.tsx';
import { Popup } from './popup.tsx';

export function More() {
  const { t } = useEditor();
  return <Popup name={t('editor.more')} icon="more">{close => <Entries close={close} />}</Popup>;
}

function Entries(props: { close: () => void }) {
  const { session, state, t, mac, leave, neighbours, processAgain, focusCanvas } = useEditor();
  const shown = (id: EditorToolId) => isToolShown(id, state().hidden, state());
  const song = createMemo(() => state().editor.song);
  const duet = createMemo(() => isDuetChart(state().editor.chart.notes));
  const entry = (name: string, icon: IconName, run: () => void, more: { keys?: string; hint?: string; disabled?: boolean } = {}) => (
    <button
      type="button" role="menuitem" aria-label={name} disabled={more.disabled ?? false}
      onClick={() => {
        run();
        props.close();
        if (!session.state.window && !session.state.find) focusCanvas();
      }}
    >
      <Icon name={icon} class="sm" />{name}
      <Show when={more.hint}>{hint => <span class="small muted ellipsis">{hint()}</span>}</Show>
      <Show when={more.keys}>{keys => <kbd>{keyLabel(keys(), t, mac)}</kbd>}</Show>
    </button>
  );
  return (
    <>
      <Show when={neighbours()}>
        {songs => (
          <>
            {entry(t('editor.previous_song'), 'left', () => leave('previous'), { disabled: !songs().previous })}
            {entry(t('editor.next_song'), 'right', () => leave('next'), { disabled: !songs().next })}
          </>
        )}
      </Show>
      <Show when={song().draft} fallback={entry(t('editor.mark_draft'), 'draft', () => void session.setStatus({ draft: true }))}>
        {entry(t('editor.mark_done'), 'done', () => void session.markDone())}
      </Show>
      {entry(t('editor.save'), 'saved', () => session.run({ do: 'save' }), { keys: 'Mod+S' })}
      <hr />
      {entry(t('editor.find'), 'search', () => session.openFind(), { keys: 'Mod+F' })}
      {entry(t('editor.tags'), 'tags', () => session.openWindow('tags'), { hint: song().tags.join(', ') })}
      <Show when={shown('duet')}>{entry(t(duet() ? 'editor.voice_names' : 'editor.duet_make'), 'duet', () => session.openWindow('duet'))}</Show>
      <Show when={shown('txt')}>{entry(t('editor.text'), 'text', () => session.openWindow('text'))}</Show>
      <Show when={shown('fix')}>{entry(t('editor.fix_spaces'), 'spaces', () => session.openWindow('fixSpaces'))}</Show>
      <Show when={shown('notes')}>
        {entry(t('editor.notes'), 'notes', () => session.openWindow('notes'), { hint: state().editor.sessionNotes.trim().split('\n')[0]! })}
      </Show>
      <Show when={shown('backup')}>{entry(t('editor.backups'), 'backup', () => session.openWindow('backups'))}</Show>
      {entry(t('editor.files'), 'files', () => session.openWindow('files'))}
      <Show when={processAgain}>{run => entry(t('editor.process_again'), 'again', () => run()())}</Show>
      <hr />
      <Show when={shown('jump0')}>{entry(t('editor.jump_start'), 'start', () => session.seek(0))}</Show>
      <Show when={shown('jumpGap')}>{entry(t('editor.jump_gap'), 'gap', () => session.seek(session.stage.editor.chart.gapMs))}</Show>
      <div class="uke-menu-slider">
        <span>{t('editor.waveform')}</span>
        <Slider
          name={t('editor.waveform')} icon="waveform" min={WAVEFORM.min - WAVEFORM.step} max={WAVEFORM.max} step={WAVEFORM.step}
          value={state().waveform || WAVEFORM.min - WAVEFORM.step} onInput={value => session.setWaveform(value < WAVEFORM.min ? 0 : value)}
        />
      </div>
      <hr />
      {entry(t('editor.help'), 'keyboard', () => session.openWindow('help'))}
      {entry(t('editor.layout'), 'tune', () => session.openWindow('layout'))}
    </>
  );
}
