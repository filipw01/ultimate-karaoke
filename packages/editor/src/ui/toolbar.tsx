/** The song's row at the top, and the one row of controls under the whole song. What belongs to a track is beside it (heads.tsx), the
 * song's settings are in the inspector, and what is rarely needed is in the menu (more.tsx). */
import { chartProblems } from '@uk/chart';
import type { EditorToolId } from '@uk/chart';
import { openDoubts } from '@uk/editor-model';
import { formatTime } from '@uk/editor-view';
import type { JSX } from '@solidjs/web';
import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';
import { SPEEDS } from '../audio.ts';
import { PROBLEMS } from '../notices.ts';
import type { SessionState } from '../session.ts';
import type { TextKey } from '../texts.ts';
import { isToolShown } from '../tools.ts';
import { useEditor } from './context.ts';
import { Slider, Tool } from './controls.tsx';
import { Icon } from './icon.tsx';
import type { IconName } from './icon.tsx';
import { More } from './more.tsx';
import { EditTools } from './tools.tsx';
import { Zoom } from './zoom.tsx';

/** A tool pressed with the pointer gives the keyboard back, so Space plays and doesn't press it again. While a part is recorded
 * nothing here answers. */
export function Controls(props: { class: string; children: JSX.Element }) {
  const { session, state, focusCanvas } = useEditor();
  return (
    <div
      class={props.class}
      inert={state().record?.phase === 'recording'}
      onClick={event => event.detail > 0 && event.target instanceof Element && event.target.closest('button:not([aria-haspopup])')
        && !session.state.window && !session.state.find && focusCanvas()}
      onPointerUp={event => event.target instanceof HTMLInputElement && event.target.type === 'range' && focusCanvas()}
    >
      {props.children}
    </div>
  );
}

const SAVING: Readonly<Record<SessionState['saving'], readonly [TextKey, IconName]>> = {
  saved: ['editor.saved', 'saved'], unsaved: ['editor.unsaved', 'sync'], saving: ['editor.saving', 'sync'], failed: ['editor.not_saved', 'error'],
};

export function SongRow() {
  const { session, state, t, leave } = useEditor();
  const song = createMemo(() => state().editor.song);
  const history = createMemo(() => state().editor.history);
  return (
    <Controls class="uke-top uke-toolbar">
      <Tool name={t('editor.back')} icon="back" onClick={() => leave()} />
      <span class="uke-song ellipsis">{song().title} <span class="muted">{song().artist}</span></span>
      <Status />
      <span class={['uke-saving', 'small', { muted: state().saving !== 'failed' }]} role="status">
        <Icon name={SAVING[state().saving][1]} class="sm" />{t(SAVING[state().saving][0])}
      </span>
      <span class="uke-gap" />
      <Problems />
      <Tool name={t('editor.undo')} icon="undo" keys="Mod+Z" disabled={!history().undo.length} onClick={() => session.run({ do: 'undo' })} />
      <Tool name={t('editor.redo')} icon="redo" keys="Mod+Shift+Z" disabled={!history().redo.length} onClick={() => session.run({ do: 'redo' })} />
      <span class="uke-sep" />
      <Tool
        name={t('editor.preview')} label={<span class="uke-caption">{t('editor.preview')}</span>} icon="tv" on={state().panels.preview}
        onClick={() => session.togglePanel('preview')}
      />
      <Tool
        name={t('editor.inspector')} label={<span class="uke-caption">{t('editor.inspector')}</span>} icon="inspector" on={state().panels.inspector}
        onClick={() => session.togglePanel('inspector')}
      />
      <More />
    </Controls>
  );
}

/** Draft or done, and the button that says so. The other one is in the menu. */
function Status() {
  const { session, state, t, leave, neighbours } = useEditor();
  const [busy, setBusy] = createSignal(false);
  const done = async () => {
    if (busy()) return;
    const then = neighbours()?.next;
    setBusy(true);
    const changed = await session.markDone();
    setBusy(false);
    if (changed && then) leave('next');
  };
  return (
    <Show when={state().editor.song.draft} fallback={<span class="small muted" title={t('editor.done_hint')}>{t('editor.done')}</span>}>
      <span class="uke-draft small" title={t('editor.draft_hint')}>{t('editor.draft')}</span>
      <Show
        when={neighbours()?.next}
        fallback={<Tool name={t('editor.mark_done')} icon="done" label={t('editor.mark_done')} disabled={busy()} onClick={() => void done()} />}
      >
        <Tool name={t('editor.done_next')} icon="doneNext" label={t('editor.done_next')} disabled={busy()} onClick={() => void done()} />
      </Show>
    </Show>
  );
}

function Problems() {
  const { session, state, t } = useEditor();
  const editor = createMemo(() => state().editor, {
    equals: (a, b) => a.chart === b.chart && a.doubts === b.doubts && a.song.draft === b.song.draft,
  });
  const problems = createMemo(() => chartProblems(editor().chart.notes).list);
  const doubts = createMemo(() => openDoubts(editor()));
  const what = () => [
    ...[...new Set(problems().map(p => p.kind))].map(kind => t(PROBLEMS[kind])), ...(doubts().length ? [t('editor.doubts_n', doubts().length)] : []),
  ].join(' · ');
  return (
    <Show when={problems().length + doubts().length}>
      {count => (
        <span class={['uke-look', { wrong: problems().length > 0 }]}>
          <Tool name={`${t('editor.next_problem')}: ${what()}`} icon="warning" label={t('editor.to_check_n', count())} onClick={() => session.nextProblem()} />
        </span>
      )}
    </Show>
  );
}

/** What moves the playhead stands in the middle. Left of it: what the pointer does and how the view goes along; right of it: how fast and
 * how loud, and the zoom. A group more goes into one of the two sides. */
export function Transport() {
  const { session, state, t, focusCanvas } = useEditor();
  const runs = () => state().playing || state().shuttle !== 0;
  const shown = (id: EditorToolId) => isToolShown(id, state().hidden, state());
  return (
    <Controls class="uke-transport uke-toolbar">
      <div class="uke-left">
        <EditTools />
        <span class="uke-sep" />
        <Show when={shown('scrollMode')}>
          <Tool
            name={t('editor.follow')} icon="follow"
            label={<span class="uke-caption">{t('editor.follow_is', t(state().follow === 'page' ? 'editor.follow_page' : 'editor.follow_steady'))}</span>}
            onClick={() => session.toggleFollow()}
          />
        </Show>
      </div>
      <div class="uke-middle">
        <Tool name={t('editor.previous_note')} icon="start" onClick={() => session.seekNote(-1)} />
        <Tool
          name={t(runs() ? 'editor.pause' : 'editor.play')} icon={runs() ? 'pause' : 'play'} keys="Space" class="uke-play"
          disabled={state().sound !== 'ready'} onClick={() => session.togglePlayback()}
        />
        <Tool name={t('editor.next_note')} icon="next" onClick={() => session.seekNote(1)} />
        <Show when={shown('loop')}>
          <Tool name={t('editor.loop')} icon="loop" keys="R" on={state().editor.loop !== null} onClick={() => session.run({ do: 'toggleLoop' })} />
        </Show>
        <Time />
        <Show when={state().shuttle}>{speed => <span class="uke-badge uke-shuttle">{speed() < 0 ? '−' : ''}{Math.abs(speed())}×</span>}</Show>
      </div>
      <div class="uke-right">
        <Show when={shown('speed')}>
          <select
            class={['uke-speed', { 'uke-has': state().speed !== 1 }]} aria-label={t('editor.speed')} title={t('editor.speed')} value={String(state().speed)}
            onChange={event => {
              session.setSpeed(Number(event.currentTarget.value));
              focusCanvas();
            }}
          >
            <For each={SPEEDS}>{speed => <option value={String(speed)}>{speed}×</option>}</For>
          </select>
        </Show>
        <span class="uke-sep" />
        <Tool name={t('editor.mute')} icon={state().muted ? 'muted' : 'volume'} on={state().muted} onClick={() => session.toggleMuted()} />
        <Slider name={t('editor.volume')} min={0} max={1} step={0.05} value={state().volume} onInput={value => session.setVolume(value)} />
        <span class="uke-sep" />
        <Zoom />
      </div>
    </Controls>
  );
}

/** The song's time at the playhead. It changes with every frame, so it isn't a signal. */
function Time() {
  const { session, onFrame } = useEditor();
  let box!: HTMLSpanElement;
  onSettled(() => {
    const show = () => {
      const text = formatTime(session.playback.playheadMs / 1000);
      if (box.textContent !== text) box.textContent = text;
    };
    show();
    return onFrame(show);
  });
  return <span class="uke-time" ref={el => (box = el)} />;
}
