/** The two panels with which the engine listens again. Over the roll and not windows: the song can be played and the notes be seen. */
import { msAt } from '@uk/editor-model';
import { formatTime, pitchName } from '@uk/editor-view';
import type { JSX } from '@solidjs/web';
import { For, Show, createMemo } from 'solid-js';
import { SOURCES } from '../audio.ts';
import type { Source } from '../audio.ts';
import { vibratoNote } from '../generate.ts';
import type { Regenerate, Sensitivity, Vibrato } from '../generate.ts';
import { languageChoices } from '../languages.ts';
import { SOURCE_NAMES, say } from '../texts.ts';
import type { TextKey } from '../texts.ts';
import { useEditor } from './context.ts';
import { Tool } from './controls.tsx';

export function Panel(props: { title: string; range: string; close: () => void; children: JSX.Element }) {
  const { session, t, focusCanvas } = useEditor();
  return (
    <section
      class="uke-panel uke-listen" aria-label={props.title}
      onKeyDown={event => {
        // While a part is recorded it only ends that
        if (event.key !== 'Escape' || session.record.recording) return;
        event.preventDefault();
        focusCanvas();
        props.close();
      }}
    >
      <div class="uke-panel-head">
        <b>{props.title}</b>
        <Tool name={t('editor.close')} icon="close" onClick={() => props.close()} />
      </div>
      <p class="small muted">{props.range}</p>
      {props.children}
    </section>
  );
}

function Sources(props: { value: Source; disabled: boolean; choose: (source: Source) => void }) {
  const { state, t } = useEditor();
  return (
    <label class="uke-panel-row">
      <span>{t('editor.listen_to')}</span>
      <select value={props.value} disabled={props.disabled} onChange={event => props.choose(event.currentTarget.value as Source)}>
        <For each={SOURCES.filter(source => state().has.has(source))}>{source => <option value={source}>{t(SOURCE_NAMES[source])}</option>}</For>
      </select>
    </label>
  );
}

const DOING: Readonly<Record<NonNullable<Regenerate['doing']>, TextKey>> = {
  words: 'editor.words_listening', hyphens: 'editor.words_splitting', notes: 'editor.notes_making',
};

export function RegeneratePanel(props: { now: Regenerate }) {
  const { session, t, locale } = useEditor();
  const tool = session.regenerate;
  const languages = createMemo(() => languageChoices(locale()));
  const busy = () => props.now.doing !== null;
  const empty = () => !props.now.words.trim();
  return (
    <Panel
      title={t('editor.regenerate')} range={`${formatTime(props.now.range.startMs / 1000)} – ${formatTime(props.now.range.endMs / 1000)}`}
      close={() => tool.close()}
    >
      <button type="button" class="button plain" onClick={() => session.playFrom(props.now.range.startMs)}>{t('editor.passage_play')}</button>
      <label class="uke-panel-row">
        <span>{t('editor.language')}</span>
        <select value={props.now.language} disabled={busy()} onChange={event => tool.set({ language: event.currentTarget.value })}>
          <option value="auto">{t('editor.language_auto')}</option>
          <For each={languages()}>{({ code, name }) => <option value={code}>{name}</option>}</For>
        </select>
      </label>
      <Sources value={props.now.source} disabled={busy()} choose={source => tool.set({ source })} />
      <label class="uke-check small">
        <input type="checkbox" checked={props.now.hyphenate} onChange={event => tool.set({ hyphenate: event.currentTarget.checked })} />
        {t('editor.words_split_auto')}
      </label>
      <button type="button" class="button" disabled={busy()} onClick={() => void tool.recognize()}>{t('editor.words_listen')}</button>
      <textarea
        class="text uke-words" aria-label={t('editor.words')} placeholder={t('editor.words')} disabled={busy()} value={props.now.words}
        onInput={event => tool.set({ words: event.currentTarget.value })}
      />
      <p class="small muted">{t('editor.words_hint')}</p>
      <Show when={props.now.confidence !== null && !busy()}>
        <p class="small muted">{t('editor.words_sure', Math.round(props.now.confidence! * 100))}</p>
      </Show>
      <Show when={props.now.doing}>{doing => <p class="small" role="status">{t(DOING[doing()])}</p>}</Show>
      <Show when={props.now.error}>{error => <p class="small uke-danger" role="alert">{say(t, error())}</p>}</Show>
      <div class="uke-actions">
        <button type="button" class="button plain" disabled={busy() || empty()} onClick={() => void tool.hyphenateWords()}>{t('editor.words_split')}</button>
        <button type="button" class="button go" disabled={busy() || empty()} onClick={() => void tool.generate()}>{t('editor.notes_make')}</button>
      </div>
    </Panel>
  );
}

const SENSITIVITIES: readonly (readonly [Sensitivity, TextKey])[] = [
  ['subtle', 'editor.sensitivity_subtle'], ['balanced', 'editor.sensitivity_balanced'], ['strict', 'editor.sensitivity_strict'],
];

export function VibratoPanel(props: { now: Vibrato }) {
  const { session, state, t } = useEditor();
  const tool = session.vibrato;
  const note = createMemo(() => vibratoNote(state().editor, props.now.noteId));
  const range = () => {
    const shown = note();
    if (!shown) return '';
    const at = (beat: number) => formatTime(msAt(state().editor, beat) / 1000);
    return `${shown.syllable.trim()} · ${pitchName(shown.pitch)} · ${at(shown.startBeat)} – ${at(shown.startBeat + shown.duration)}`;
  };
  return (
    <Panel title={t('editor.vibrato')} range={range()} close={() => tool.close()}>
      <p class="small">{t('editor.vibrato_hint')}</p>
      <Sources value={props.now.source} disabled={props.now.doing} choose={source => tool.set({ source })} />
      <label class="uke-panel-row">
        <span>{t('editor.sensitivity')}</span>
        <select
          value={props.now.sensitivity} disabled={props.now.doing} onChange={event => tool.set({ sensitivity: event.currentTarget.value as Sensitivity })}
        >
          <For each={SENSITIVITIES}>{([value, name]) => <option value={value}>{t(name)}</option>}</For>
        </select>
      </label>
      <button type="button" class="button" disabled={props.now.doing || !note()} onClick={() => void tool.analyze()}>{t('editor.vibrato_find')}</button>
      <Show when={props.now.doing}><p class="small" role="status">{t('editor.words_listening')}</p></Show>
      <Show when={props.now.error}>{error => <p class="small uke-danger" role="alert">{say(t, error())}</p>}</Show>
      <Show when={props.now.parts.length}>
        <div class="uke-rows">
          <For each={props.now.parts}>
            {part => <div class="uke-entry small"><span>{formatTime(part.start_sec)} – {formatTime(part.end_sec)}</span><b>{pitchName(part.pitch)}</b></div>}
          </For>
        </div>
        <button type="button" class="button go" disabled={!note()} onClick={() => tool.apply()}>{t('editor.vibrato_apply', props.now.parts.length)}</button>
      </Show>
    </Panel>
  );
}
