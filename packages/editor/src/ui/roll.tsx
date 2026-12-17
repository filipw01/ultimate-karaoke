import { Show, createMemo, createSignal, onSettled } from 'solid-js';
import { PROBLEMS, doubtText } from '../notices.ts';
import { runCanvas } from './canvas.ts';
import type { ShownTip } from './canvas.ts';
import { useEditor } from './context.ts';
import { Find } from './find.tsx';
import { ContextMenu } from './menu.tsx';
import { RegeneratePanel, VibratoPanel } from './generate.tsx';
import { UsdbOffer } from './song.tsx';
import { DownbeatPanel } from './timing.tsx';
import { RecordPanel, VoiceBadge } from './voices.tsx';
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
        <Mode />
        <VoiceBadge />
        <Show when={state().offered.length}><UsdbOffer /></Show>
        <Show when={state().downbeatPanel}><DownbeatPanel /></Show>
        <Show when={state().regenerate}>{now => <RegeneratePanel now={now()} />}</Show>
        <Show when={state().vibrato}>{now => <VibratoPanel now={now()} />}</Show>
        <Show when={state().record}>{now => <RecordPanel now={now()} />}</Show>
        <Show when={state().find}><Find /></Show>
        <Show when={state().menu}><ContextMenu /></Show>
      </div>
      <div class="uke-bar" inert={state().record?.phase === 'recording'} title={t('editor.song_bar')}><canvas ref={el => (bar = el)} /></div>
    </>
  );
}

const PICKS: Readonly<Record<string, TextKey>> = {
  gap: 'editor.pick_gap', start: 'editor.pick_start', end: 'editor.pick_end', downbeat: 'editor.pick_downbeat',
};

/** What the next click does, while it isn't the usual. */
function Mode() {
  const { session, state, t } = useEditor();
  const text = createMemo(() => {
    const { pickMode, aligning, clipboard } = state().editor;
    if (pickMode) return t(PICKS[pickMode]!);
    if (aligning) return t('editor.aligning');
    return clipboard && t(clipboard.mode === 'cut' ? 'editor.pasting_cut' : 'editor.pasting_copied', clipboard.notes.length);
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
