import { Show, createMemo, createSignal, onSettled } from 'solid-js';
import { PROBLEMS, doubtText } from '../notices.ts';
import { runCanvas } from './canvas.ts';
import type { ShownTip } from './canvas.ts';
import { useEditor } from './context.ts';
import { Find } from './find.tsx';
import { Heads } from './heads.tsx';
import { RangeChip } from './range.tsx';
import { playheadBeat } from '@uk/editor-view';
import { Tool } from './controls.tsx';
import { ContextMenu } from './menu.tsx';
import { LyricField } from './lyric.tsx';
import { RegeneratePanel, VibratoPanel } from './generate.tsx';
import { DownbeatPanel } from './timing.tsx';
import { RecordPanel, Countdown } from './voices.tsx';
import { say } from '../texts.ts';
import type { TextKey } from '../texts.ts';

/** The piano roll, what lies over it, and the bar with the whole song. */
export function Roll(props: { canvas: (element: HTMLCanvasElement) => void; onFrame: () => void }) {
  const { session, state, t, theme } = useEditor();
  let canvas!: HTMLCanvasElement;
  let bar!: HTMLCanvasElement;
  const [tip, setTip] = createSignal<ShownTip | null>(null);
  onSettled(() => runCanvas({ session, canvas, bar, theme, onFrame: () => props.onFrame(), onTip: setTip }));
  return (
    <>
      <Heads />
      <div class="uke-roll">
        <canvas
          ref={el => {
            canvas = el;
            props.canvas(el);
          }}
          tabindex={0}
          inert={state().record?.phase === 'recording'}
          aria-label={t('editor.piano_roll')}
        />
        <Show when={tip()}>
          {shown => (
            <div class="uke-tip" style={{ left: `${shown().x + 12}px`, top: `${shown().y - 40}px` }}>
              {[
                ...shown().problems.map(kind => t(PROBLEMS[kind])), ...shown().doubts.map(doubt => say(t, doubtText(doubt))),
                ...(shown().joined ? [t('editor.tip_joined')] : []),
              ].join(' · ')}
            </div>
          )}
        </Show>
        <Show when={state().record?.phase === 'recording'}><Countdown /></Show>
        <Show when={state().downbeatPanel}><DownbeatPanel /></Show>
        <Show when={state().regenerate}>{now => <RegeneratePanel now={now()} />}</Show>
        <Show when={state().vibrato}>{now => <VibratoPanel now={now()} />}</Show>
        <Show when={state().record}>{now => <RecordPanel now={now()} />}</Show>
        <Show when={state().find}><Find /></Show>
        <Show when={state().writing}><LyricField /></Show>
        <Show when={state().menu}><ContextMenu /></Show>
      </div>
      <StatusLine />
      <div class="uke-bar" inert={state().record?.phase === 'recording'}>
        <canvas ref={el => (bar = el)} tabindex={0} role="slider" aria-label={t('editor.song_bar')} title={t('editor.song_bar')} />
      </div>
    </>
  );
}

const PICKS: Readonly<Record<string, TextKey>> = {
  gap: 'editor.pick_gap', start: 'editor.pick_start', end: 'editor.pick_end', downbeat: 'editor.pick_downbeat',
};

/** What the next click does, while it isn't the usual. */
function StatusLine() {
  const { session, state, t, onFrame, focusCanvas } = useEditor();
  const beat = () => Math.floor(playheadBeat(session.stage, session.playback));
  const [position, setPosition] = createSignal(beat());
  onSettled(() => onFrame(() => setPosition(beat())));
  const selected = createMemo(() => {
    const { selection } = state().editor;
    return selection.kind === 'notes' ? selection.ids.size : 0;
  });
  return (
    <footer class="uke-status" inert={state().record?.phase === 'recording'}
      onClick={e => e.detail > 0 && e.target instanceof Element && e.target.closest('button') && focusCanvas()}>
      <span>{t('editor.beat', position())}</span>
      <Show when={selected()}>
        <span class="uke-chip small">
          {t('editor.selected_n', selected())}
          <Tool name={t('editor.show_selected')} icon="goTo" onClick={() => session.showSelected()} />
          <Tool name={t('editor.deselect')} icon="close" onClick={() => session.deselect()} />
        </span>
      </Show>
      <RangeChip />
      <Mode />
      <span class="uke-gap" />
      <Show when={(state().singing || state().tracing) && state().record?.phase !== 'recording'}>
        <span class={['uke-badge', { 'uke-mic': state().singing }]}>{t(state().singing ? 'editor.mic' : 'editor.vocal_trace')}</span>
      </Show>
    </footer>
  );
}

function Mode() {
  const { session, state, t } = useEditor();
  const text = createMemo(() => {
    const { pickMode, aligning, clipboard } = state().editor;
    if (pickMode) return t(PICKS[pickMode]!);
    if (aligning) return t('editor.aligning');
    if (clipboard) return t(clipboard.mode === 'cut' ? 'editor.pasting_cut' : 'editor.pasting_copied', clipboard.notes.length);
    return state().tool === 'blade' && t('editor.blade_hint');
  });
  return (
    <Show when={text()}>
      {shown => (
        <div class="uke-mode" role="status">
          <span>{shown()}</span>
          <button type="button" class="button plain" onClick={() => session.run({ do: 'escape' })}>{t('editor.cancel')}</button>
        </div>
      )}
    </Show>
  );
}
