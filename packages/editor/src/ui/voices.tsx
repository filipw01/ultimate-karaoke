/** Singing: the tools beside the notes for the singer's and one's own voice, and the panel that records a silenced part again. */
import { formatTime } from '@uk/editor-view';
import { For, Show, createMemo, onSettled } from 'solid-js';
import { LEAD_IN_MS } from '../record.ts';
import type { RecordState } from '../record.ts';
import { say } from '../texts.ts';
import type { TextKey } from '../texts.ts';
import { isToolShown } from '../tools.ts';
import { TOLERANCES } from '../voices.ts';
import type { Tolerance } from '../voices.ts';
import { useEditor } from './context.ts';
import { NamedTool, Slider, Tool } from './controls.tsx';
import { Panel } from './generate.tsx';

const TOLERANCE_NAMES: Readonly<Record<Tolerance, TextKey>> = { 1: 'editor.tolerance_hard', 2: 'editor.tolerance_medium', 3: 'editor.tolerance_easy' };

// ──── Beside the notes ────

export function VoiceTools() {
  const { session, state, t } = useEditor();
  const tool = session.voices;
  const mic = () => isToolShown('mic', state().hidden, state());
  const vocal = () => isToolShown('vocal', state().hidden, state());
  // Switched on, they wait for the song's sound first
  const waits = (on: boolean, loading: boolean) => (loading || (on && state().sound === 'loading')) && t('editor.voice_waits');
  return (
    <>
      <Show when={vocal()}>
        <NamedTool
          name={t('editor.vocal_trace')} icon="vocal" keys="V" on={state().tracing} waits={waits(state().traceShown, state().traceLoading)}
          onClick={() => tool.toggleTrace()}
        >
          {(state().tracing || state().traceShown) && (
            <Tool
              name={t('editor.trace_shown')} icon={state().traceShown ? 'shown' : 'hidden'} keys="Shift+V" on={state().traceShown}
              onClick={() => tool.toggleTraceShown()}
            />
          )}
        </NamedTool>
      </Show>
      <Show when={isToolShown('pitch', state().hidden, state())}>
        <NamedTool
          name={t('editor.pitch_line')} icon="pitch" on={state().pitchLine} waits={waits(state().pitchLine, state().lineLoading)}
          onClick={() => tool.togglePitchLine()}
        />
      </Show>
      <Show when={mic()}>
        <NamedTool
          name={t('editor.mic')} icon="mic" keys="T" on={state().singing}
          waits={state().singing && state().micOpen === 'opening' && t('editor.mic_opening')} onClick={() => void tool.toggleSinging()}
        />
        <Show when={state().hasSung}>
          <NamedTool
            name={t('editor.sung_shown')} label={t('editor.sung')} icon={state().sungShown ? 'shown' : 'hidden'} keys="Shift+T" on={state().sungShown}
            onClick={() => tool.toggleSung()}
          >
            <Tool name={t('editor.sung_clear')} icon="clear" onClick={() => tool.clearSung()} />
            <Tool name={t('editor.sung_export')} icon="export" onClick={() => void tool.exportSung()} />
          </NamedTool>
        </Show>
        <Show when={state().singing}>
          <div class="uke-singing">
            <Level />
            <MicrophoneChoice />
            <Gain />
            <select
              class="uke-choice" aria-label={t('editor.tolerance')} title={t('editor.tolerance')} value={String(state().tolerance)}
              onChange={event => tool.setTolerance(Number(event.currentTarget.value) as Tolerance)}
            >
              <For each={TOLERANCES}>{tolerance => <option value={String(tolerance)}>{t(TOLERANCE_NAMES[tolerance])} (±{tolerance})</option>}</For>
            </select>
          </div>
        </Show>
      </Show>
    </>
  );
}

/** What comes in, with the loudest of the last moments. Thirty times a second, so it isn't a signal. */
function Level() {
  const { session, t } = useEditor();
  let box!: HTMLDivElement;
  onSettled(() => {
    const show = () => {
      const { now, peak, overloaded } = session.microphone.level;
      box.style.setProperty('--now', String(now));
      box.style.setProperty('--peak', String(peak));
      box.classList.toggle('uke-loud', overloaded);
    };
    show();
    return session.microphone.onLevel(show);
  });
  return (
    <div class="uke-level" role="img" aria-label={t('editor.mic_level')} title={t('editor.mic_level')} ref={el => (box = el)}>
      <i /><b />
    </div>
  );
}

function Gain() {
  const { session, state, t } = useEditor();
  return <Slider name={t('editor.mic_gain')} min={0} max={2} step={0.05} value={state().micGain} onInput={gain => session.voices.setGain(gain)} />;
}

/** Only where there is something to choose. */
function MicrophoneChoice(props: { disabled?: boolean }) {
  const { session, state, t } = useEditor();
  const chosen = createMemo(() => {
    const { microphones, micId } = state();
    return (microphones.find(mic => mic.id === micId) ?? microphones.find(mic => mic.isDefault) ?? microphones[0])?.id ?? '';
  });
  return (
    <Show when={state().microphones.length > 1}>
      <select
        class="uke-choice" aria-label={t('editor.mic_which')} title={t('editor.mic_which')} disabled={!!props.disabled} value={chosen()}
        onPointerDown={() => void session.microphone.refresh()} onChange={event => void session.voices.chooseMicrophone(event.currentTarget.value)}
      >
        <For each={state().microphones}>{mic => <option value={mic.id}>{mic.name}</option>}</For>
      </select>
    </Show>
  );
}

// ──── A silenced part is sung again ────

export function RecordPanel(props: { now: RecordState }) {
  const { session, state, t } = useEditor();
  const tool = session.record;
  const busy = () => props.now.doing === 'use';
  return (
    <Panel
      title={t('editor.record')} range={`${formatTime(props.now.passage.startMs / 1000)} – ${formatTime(props.now.passage.endMs / 1000)}`}
      close={() => tool.close()}
    >
      <Show when={props.now.phase !== 'review'}>
        <MicrophoneChoice disabled={props.now.phase === 'recording'} />
        <div class="uke-panel-row"><Level /><Gain /></div>
        <Overload />
        <Show when={state().micOpen === 'opening'}><p class="small muted" role="status">{t('editor.mic_opening')}</p></Show>
      </Show>
      <Show when={props.now.phase === 'ready'}>
        <p class="small muted">{t('editor.record_hint', LEAD_IN_MS / 1000)}</p>
        <button type="button" class="button plain" onClick={() => session.playFrom(props.now.passage.startMs)}>{t('editor.passage_play')}</button>
        <button type="button" class="button go" disabled={state().micOpen === 'opening'} onClick={() => void tool.start()}>{t('editor.record_start')}</button>
      </Show>
      <Show when={props.now.phase === 'recording'}>
        <div class="uke-actions">
          <button type="button" class="button plain" onClick={() => tool.stop(false)}>{t('editor.cancel')}</button>
          <button type="button" class="button stop" onClick={() => tool.stop(true)}>{t('editor.record_stop')}</button>
        </div>
      </Show>
      <Show when={props.now.phase === 'review'}>
        <button type="button" class="button plain" disabled={busy()} onClick={() => void tool.listen()}>
          {t(props.now.playing ? 'editor.take_stop' : 'editor.take_listen')}
        </button>
        <Show when={props.now.words}><p class="uke-heard">{props.now.words}</p></Show>
        <Show when={props.now.doing}>
          {doing => <p class="small muted" role="status">{t(doing() === 'use' ? 'editor.saving' : 'editor.words_listening')}</p>}
        </Show>
      </Show>
      <Show when={props.now.error}>{error => <p class="small uke-danger" role="alert">{say(t, error())}</p>}</Show>
      <Show when={props.now.phase === 'review'}>
        <div class="uke-actions">
          <button type="button" class="button plain" disabled={busy()} onClick={() => tool.again()}>{t('editor.take_again')}</button>
          <button type="button" class="button" disabled={busy()} onClick={() => void tool.use({ notes: true })}>{t('editor.take_notes')}</button>
          <button type="button" class="button go" disabled={busy()} onClick={() => void tool.use()}>{t('editor.take_use')}</button>
        </div>
      </Show>
    </Panel>
  );
}

function Overload() {
  const { session, t } = useEditor();
  let line!: HTMLParagraphElement;
  onSettled(() => {
    const show = () => void (line.style.visibility = session.microphone.level.overloaded ? 'visible' : 'hidden');
    show();
    return session.microphone.onLevel(show);
  });
  return <p class="small uke-danger" ref={el => (line = el)}>{t('editor.mic_loud')}</p>;
}

// ──── Over the roll ────

export function Countdown() {
  const { session, t, onFrame } = useEditor();
  let box!: HTMLDivElement;
  onSettled(() => {
    const show = () => {
      const left = session.leadInMs;
      const text = left > 0 ? String(Math.ceil(left / 1000)) : t('editor.record_running');
      if (box.textContent !== text) box.textContent = text;
      box.className = left > 0 ? 'uke-countdown' : 'uke-badge uke-mic';
      box.style.setProperty('--left', String(left / LEAD_IN_MS));
    };
    show();
    return onFrame(show);
  });
  return <div role="status" ref={el => (box = el)} />;
}
