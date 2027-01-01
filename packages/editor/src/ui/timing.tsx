/** BPM, GAP, START, END and the grid: in the inspector, in the tapper's window, and the downbeat's panel over the roll. */
import {
  SIGNATURE_DENOMINATORS, SIGNATURE_NUMERATORS, TAP_MULTIPLIERS, bpmConcern, downbeatBeat, metronomeIntervals, multipliedBpm, resetDownbeat,
  setEnd, setMetronome, setStart, startPastFirstNote, tappedBpm,
} from '@uk/editor-model';
import type { PickMode } from '@uk/editor-model';
import { For, Show, createEffect, createMemo } from 'solid-js';
import { languageChoices, languageCodes, languageHeader } from '../languages.ts';
import type { TextKey } from '../texts.ts';
import { isToolShown } from '../tools.ts';
import { useEditor } from './context.ts';
import { Dialog, Field, Tool } from './controls.tsx';
import type { IconName } from './icon.tsx';

/** The song's settings, in the inspector. */
export function SongSettings() {
  const { session, state, t } = useEditor();
  const shown = (id: 'tap' | 'start' | 'end') => isToolShown(id, state().hidden, state());
  const chart = createMemo(() => state().editor.chart);
  const late = () => startPastFirstNote(state().editor);
  return (
    <>
    <section><Names /></section>
    <section class="uke-settings">
      <div class="uke-setting">
        <Bpm />
        <Show when={shown('tap')}><Tool name={t('editor.tap')} icon="tap" label={t('editor.tap')} onClick={() => session.openTapper()} /></Show>
      </div>
      <Place mode="gap" label="GAP" hint={'editor.gap_set'} keys="Mod+G" value={`${chart().gapMs} ms`} />
      <Show when={shown('start')}>
        <Place
          mode="start" label={t('editor.start')} hint={late() ? 'editor.start_late' : 'editor.start_set'} warn={late()}
          value={chart().startSec === null ? null : `${chart().startSec!.toFixed(2)} s`}
          remove={'editor.start_remove'} onRemove={() => session.change(editor => setStart(editor, null))}
        />
      </Show>
      <Show when={shown('end')}>
        <Place
          mode="end" label={t('editor.end')} hint={'editor.end_set'} keys="Mod+E" value={chart().endMs === null ? null : `${chart().endMs} ms`}
          remove={'editor.end_remove'} onRemove={() => session.change(editor => setEnd(editor, null))}
        />
      </Show>
      <Tool name={t('editor.help_align')} label={t('editor.help_align')} icon="align" keys="Shift+B" on={state().editor.aligning} onClick={() => session.toggleAlign()} />
      <Show when={isToolShown('metronome', state().hidden, state())}>
        <Tool name={t('editor.downbeat')} label={t('editor.downbeat')} icon="downbeat" on={state().downbeatPanel} onClick={() => session.toggleDownbeatPanel()} />
      </Show>
      <Tool
        name={t('editor.tags')} icon="tags" onClick={() => session.openWindow('tags')}
        label={<><span class="muted">{t('editor.tags')}</span> <span class="ellipsis">{state().editor.song.tags.join(', ')}</span></>}
      />
    </section>
    </>
  );
}

/** They are in the song's file at once, and Ctrl+Z leaves them. */
function Names() {
  const { session, state, t, locale } = useEditor();
  const song = createMemo(() => state().editor.song);
  const choices = createMemo(() => languageChoices(locale()));
  // None, two of them, or one that isn't in the list: shown as it is written
  const other = () => languageCodes(song().language).length !== 1 || song().language.includes(',');
  const language = () => (other() ? '' : languageCodes(song().language)[0]!);
  let select!: HTMLSelectElement;
  const name = (key: 'title' | 'artist', text: TextKey) => (
    <>
      <span>{t(text)}</span>
      <Field name={t(text)} value={song()[key]} onType={typed => session.rename({ [key]: typed.trim() })} />
    </>
  );
  return (
    <div class="uke-form-rows">
      {name('title', 'editor.song_title')}
      {name('artist', 'editor.song_artist')}
      <span>{t('editor.language')}</span>
      <select
        ref={el => (select = el)} class="uke-choice" aria-label={t('editor.language')} value={language()}
        onChange={event => void session.rename({ language: languageHeader(event.currentTarget.value) }).then(() => (select.value = language()))}
      >
        <Show when={other()}><option value="">{song().language || t('editor.not_set')}</option></Show>
        <For each={choices()}>{({ code, name }) => <option value={code}>{name}</option>}</For>
      </select>
    </div>
  );
}

function Bpm() {
  const { session, state, t, focusCanvas } = useEditor();
  const bpm = createMemo(() => state().editor.chart.bpm);
  let field!: HTMLInputElement;
  const show = (value: number) => {
    field.value = String(value);
  };
  createEffect(bpm, show);
  return (
    <label class="uke-value" title={t('editor.bpm_hint')}>
      BPM
      <input
        ref={el => (field = el)} type="text" class="text uke-number" inputmode="decimal" autocomplete="off"
        onChange={() => {
          session.setBpm(parseFloat(field.value.replace(',', '.')));
          // Refused, or not confirmed yet
          show(session.stage.editor.chart.bpm);
        }}
        onKeyDown={event => {
          if (event.key === 'Escape') show(session.stage.editor.chart.bpm);
          if (event.key === 'Escape' || event.key === 'Enter') focusCanvas();
        }}
      />
    </label>
  );
}

/** A moment of the song that is set by a click on the canvas. */
function Place(props: {
  mode: PickMode; label: string; hint: TextKey; keys?: string; value: string | null; warn?: boolean; remove?: TextKey; onRemove?: () => void;
}) {
  const { session, state, t } = useEditor();
  return (
    <span class="uke-value uke-setting">
      <Tool
        name={`${props.label}: ${t(props.hint)}`} {...(props.keys && { keys: props.keys })} on={state().editor.pickMode === props.mode}
        {...(props.warn && { icon: 'warning' as IconName, class: 'uke-problems' })} onClick={() => session.pick(props.mode)}
        label={<><span class="muted">{props.label}</span> <span class={{ muted: props.value === null }}>{props.value ?? t('editor.not_set')}</span></>}
      />
      <Show when={props.value !== null && props.remove}>
        {remove => <Tool name={t(remove())} icon="close" class="uke-small" onClick={() => props.onRemove?.()} />}
      </Show>
    </span>
  );
}

// ──── The tapper ────

export function TapWindow() {
  const { session, state, t } = useEditor();
  const tapped = createMemo(() => tappedBpm(state().taps));
  let body!: HTMLDivElement;
  return (
    <Dialog title={t('editor.tap')} close={() => session.openWindow(null)}>
      {/* A button pressed with the pointer gives the keyboard back, so Enter taps and Space plays */}
      <div class="uke-tapper" tabindex={-1} ref={el => (body = el)} onClick={event => event.detail > 0 && state().window === 'tap' && body.focus()}>
        <p class="small muted">{t('editor.tap_hint')}</p>
        <div class="uke-tapped" role="status">
          <Show when={tapped() !== null} fallback={<span class="muted">{t('editor.tap_wait')}</span>}><b>{tapped()!.toFixed(1)}</b> BPM</Show>
          <span class="small muted">{t('editor.tap_count', state().taps.length)}</span>
        </div>
        <button
          type="button" class="button go uke-tap" onPointerDown={event => event.button === 0 && session.tap(event.timeStamp)}
          onClick={event => event.detail === 0 && session.tap(event.timeStamp)}
        >
          {t('editor.tap_button')}
        </button>
        <div class="uke-group uke-center">
          <Tool name={t('editor.jump_start')} icon="start" onClick={() => session.seek(0)} />
          <Tool name={t('editor.jump_gap')} icon="gap" onClick={() => session.seek(session.stage.editor.chart.gapMs)} />
          <Tool
            name={t(state().playing ? 'editor.pause' : 'editor.play')} icon={state().playing ? 'pause' : 'play'} keys="Space"
            onClick={() => session.togglePlayback()}
          />
          <Tool name={t('editor.tap_again')} label={t('editor.tap_again')} onClick={() => session.clearTaps()} />
        </div>
        <Show when={tapped()}>
          {bpm => (
            <>
              <p class="small muted">{t('editor.tap_choose')}</p>
              <div class="uke-multiples">
                <For each={TAP_MULTIPLIERS}>
                  {multiplier => {
                    const result = () => multipliedBpm(bpm(), multiplier);
                    return (
                      <button
                        type="button" class={['button', { plain: bpmConcern(result()) !== null }]} disabled={bpmConcern(result()) === 'tooLow'}
                        onClick={() => session.useTapped(multiplier)}
                      >
                        <span class="small">{multiplier}×</span> {result().toFixed(1)}
                      </button>
                    );
                  }}
                </For>
              </div>
            </>
          )}
        </Show>
      </div>
    </Dialog>
  );
}

export function LowBpmWindow() {
  const { session, state, t } = useEditor();
  // It stays while the window closes
  const { bpm, from } = session.state.lowBpm!;
  const back = () => session.openWindow(from);
  return (
    <Dialog title={t('editor.bpm_low_title', bpm)} close={back}>
      <p>{t('editor.bpm_low_text', Math.round(bpm / 4))}</p>
      <div class="uke-actions">
        <button type="button" class="button plain" data-first onClick={back}>{t('editor.cancel')}</button>
        <button type="button" class="button" disabled={state().window !== 'lowBpm'} onClick={() => session.setBpm(bpm, { sure: true })}>
          {t('editor.bpm_use', bpm)}
        </button>
      </div>
    </Dialog>
  );
}

// ──── The downbeat ────

/** Over the roll and not a window: the downbeat is chosen with a click on the canvas. */
export function DownbeatPanel() {
  const { session, state, t } = useEditor();
  const chart = createMemo(() => state().editor.chart);
  const metronome = () => chart().metronome;
  const none = () => metronome().anchorBeat === null;
  const number = (value: number) => String(Math.round(value * 1000) / 1000);
  const select = (name: string, values: readonly number[], which: 'numerator' | 'denominator') => (
    <select
      aria-label={name} disabled={none()} value={String(metronome()[which])}
      onChange={event => session.change(editor => setMetronome(editor, { [which]: Number(event.currentTarget.value) }))}
    >
      <For each={[...new Set([...values, metronome()[which]])].sort((a, b) => a - b)}>{value => <option value={String(value)}>{value}</option>}</For>
    </select>
  );
  return (
    <section class="uke-panel" aria-label={t('editor.downbeat')}>
      <div class="uke-panel-head">
        <b>{t('editor.downbeat')}</b>
        <Tool name={t('editor.close')} icon="close" onClick={() => session.toggleDownbeatPanel()} />
      </div>
      <button type="button" class="button" aria-pressed={state().editor.pickMode === 'downbeat' ? 'true' : 'false'} onClick={() => session.pick('downbeat')}>
        {t('editor.downbeat_pick')}
      </button>
      <p class="small muted">
        {none() ? t('editor.downbeat_none') : t('editor.downbeat_at', number(downbeatBeat(chart())), number(metronomeIntervals(chart()).measure))}
      </p>
      <div class="uke-panel-row">
        <span>{t('editor.signature')}</span>
        {select(t('editor.signature'), SIGNATURE_NUMERATORS, 'numerator')} / {select(t('editor.signature'), SIGNATURE_DENOMINATORS, 'denominator')}
      </div>
      <div class="uke-panel-row">
        <span>{t('editor.click_speed')}</span>
        <Tool
          name={t('editor.click_slower')} label="−" disabled={none()}
          onClick={() => session.change(editor => setMetronome(editor, { speed: editor.chart.metronome.speed / 2 }))}
        />
        {metronome().speed}×
        <Tool
          name={t('editor.click_faster')} label="+" disabled={none()}
          onClick={() => session.change(editor => setMetronome(editor, { speed: editor.chart.metronome.speed * 2 }))}
        />
      </div>
      <button type="button" class="button plain" disabled={none() && chart().downbeatOffsetMs === null} onClick={() => session.change(resetDownbeat)}>
        {t('editor.reset')}
      </button>
    </section>
  );
}
