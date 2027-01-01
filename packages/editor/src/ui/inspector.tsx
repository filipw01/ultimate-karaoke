import { For, Show, createMemo } from 'solid-js';
import { loopMs, msAt, namesOf, noteTypeOf, primaryNote, problemsOf, selectedBreak } from '@uk/editor-model';
import { formatTime, pitchName } from '@uk/editor-view';
import { NOTE_TYPES } from '../menus.ts';
import { PROBLEMS, doubtText, nameOf } from '../notices.ts';
import { say } from '../texts.ts';
import type { InspectorTab } from '../panels.ts';
import type { TextKey } from '../texts.ts';
import { useEditor } from './context.ts';
import { SongSettings } from './timing.tsx';

const TABS: readonly (readonly [InspectorTab, TextKey])[] = [['note', 'editor.tab_note'], ['song', 'editor.tab_song'], ['check', 'editor.tab_check']];

/** The selected note, the song's settings, and what should be looked at. Notes are edited in the roll and its menus. */
export function Inspector() {
  const { session, state, t, focusCanvas } = useEditor();
  const editor = createMemo(() => state().editor);
  const note = createMemo(() => primaryNote(editor()));
  const loop = createMemo(() => loopMs(editor()));
  // The list follows edits, not changes to selection or the playhead.
  const source = createMemo(() => editor(), {
    equals: (a, b) => a.chart === b.chart && a.doubts === b.doubts && a.song === b.song,
  });
  const issues = createMemo(() => problemsOf(source()));
  const isAtDoubt = () => {
    const last = editor().lastProblem;
    return !!last && 'doubt' in last && editor().doubts.includes(last.doubt);
  };
  const tab = () => state().inspectorTab;
  return (
    <aside class="uke-inspector" inert={state().record?.phase === 'recording'}
      onClick={e => e.detail > 0 && e.target instanceof Element && e.target.closest('button') && !state().window && focusCanvas()}>
      <div class="uke-tabs" role="tablist">
        <For each={TABS}>
          {([name, text]) => (
            <button type="button" role="tab" aria-selected={tab() === name ? 'true' : 'false'} onClick={() => session.openInspector(name)}>{t(text)}</button>
          )}
        </For>
      </div>
      <Show when={tab() === 'song'}><SongSettings /></Show>
      <Show when={tab() === 'note'}>
      <section>
        <h3>{t('editor.legend_selected')}</h3>
        <Show when={note()} fallback={<span class="muted">{selectedBreak(editor()) ? t('editor.break_at', selectedBreak(editor())!.startBeat) : t('editor.help_select_one')}</span>}>
          {n => <dl>
            <dt>{t('editor.syllable')}</dt><dd>{n().syllable}</dd>
            <dt>{t('editor.word_end')}</dt><dd>{t(n().syllable.endsWith(' ') ? 'editor.yes' : 'editor.no')}</dd>
            <dt>{t('editor.note_pitch')}</dt><dd>{pitchName(n().pitch)} · {n().pitch}</dd>
            <dt>{t('editor.beat_length')}</dt><dd>{n().startBeat}, {n().duration}</dd>
            <dt>{t('editor.note_type')}</dt><dd>{t(NOTE_TYPES.find(type => type.type === noteTypeOf(n()))!.name)}</dd>
            <Show when={n().singer}>{singer => <>
              <dt>{t('editor.editing')}</dt><dd>{singer() === 'both' ? t('editor.tones_both') : say(t, nameOf(namesOf(editor()), singer() === 2 ? 2 : 1))}</dd>
            </>}</Show>
            <Show when={n().confidence !== undefined}><dt>{t('editor.confidence')}</dt><dd>{n().confidence?.toFixed(2)}</dd></Show>
          </dl>}
        </Show>
      </section>
      <Show when={loop()}>{range =>
        <section>
          <h3>{t('editor.loop')} · {formatTime(range().startMs / 1000)} – {formatTime(range().endMs / 1000)}</h3>
          <button type="button" onClick={() => session.playFrom(range().startMs)}>{t('editor.passage_play')}</button>
          <button type="button" onClick={() => session.regenerate.open({ ...range(), of: 'loop' })}>{t('editor.regenerate_loop')}</button>
        </section>}
      </Show>
      </Show>
      <Show when={tab() === 'check'}>
      <section class="uke-issues">
        <h3>{t('editor.doubts_n', issues().length)}</h3>
        <div>
          <For each={issues()}>{issue =>
            <p class={{ current: editor().lastProblem?.beat === issue.beat && editor().lastProblem?.kind === issue.kind }}>
              <time>{formatTime(msAt(editor(), issue.beat) / 1000)}</time>
              {'doubt' in issue ? say(t, doubtText(issue.doubt)) : t(PROBLEMS[issue.kind])}
            </p>}
          </For>
        </div>
        <Show when={issues().length}>
          <button type="button" onClick={() => session.nextProblem()}>{t('editor.next_problem')}</button>
        </Show>
        <Show when={editor().doubts.length}>
          <button type="button" aria-label={t('editor.doubt_fine')} disabled={!isAtDoubt()} onClick={() => session.dismissDoubt()}>{t('editor.doubt_fine')}</button>
          <button type="button" aria-label={t('editor.doubts_fine')} onClick={() => session.dismissDoubt({ all: true })}>{t('editor.doubts_fine')}</button>
        </Show>
      </section>
      </Show>
    </aside>
  );
}
