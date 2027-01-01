import { For, Show, createMemo } from 'solid-js';
import type { ChartNote } from '@uk/chart';
import {
  loopMs, lyricOf, moveNotes, msAt, namesOf, noteTypeOf, primaryNote, problemsOf, selectedBreak, selectedNotes, setLength, setLyric, setWordEnd,
} from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import { formatTime, pitchName, pitchOf } from '@uk/editor-view';
import { NOTE_TYPES, setType } from '../menus.ts';
import { PROBLEMS, doubtText, nameOf } from '../notices.ts';
import { say } from '../texts.ts';
import type { InspectorTab } from '../panels.ts';
import type { TextKey } from '../texts.ts';
import { useEditor } from './context.ts';
import { Field } from './controls.tsx';
import { SongSettings } from './timing.tsx';

const TABS: readonly (readonly [InspectorTab, TextKey])[] = [['note', 'editor.tab_note'], ['song', 'editor.tab_song'], ['check', 'editor.tab_check']];

/** The selected note, the song's settings, and what should be looked at. */
export function Inspector() {
  const { session, state, t, focusCanvas } = useEditor();
  const editor = createMemo(() => state().editor);
  const note = createMemo(() => primaryNote(editor()));
  const notes = createMemo(() => selectedNotes(editor()));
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
        <h3>{notes().length > 1 ? t('editor.selected_n', notes().length) : t('editor.legend_selected')}</h3>
        <Show when={notes().length > 1}><ManyNotes notes={notes()} /></Show>
        <Show when={notes().length < 2}>
          <Show when={note()} fallback={<span class="muted">{selectedBreak(editor()) ? t('editor.break_at', selectedBreak(editor())!.startBeat) : t('editor.help_select_one')}</span>}>
            {n => <OneNote note={n()} />}
          </Show>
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

const whole = (text: string): number | null => (/^\s*[-−]?\d+\s*$/.test(text) ? Number(text.replace('−', '-')) : null);

/** Every change is an undo step, and what was changed stays on the screen. */
function useNotes() {
  const { session } = useEditor();
  const edit = (change: (editor: EditorState) => EditorState) => session.change(change, { show: true });
  return {
    edit,
    move: (beats: number) => edit(editor => moveNotes(editor, { beats })),
    transpose: (pitch: number) => edit(editor => moveNotes(editor, { pitch })),
    typeLength: (text: string) => {
      const beats = whole(text);
      if (beats !== null) edit(editor => setLength(editor, beats));
    },
    stepLength: (by: number) => edit(editor => setLength(editor, { by })),
  };
}

function OneNote(props: { note: ChartNote }) {
  const { session, state, t } = useEditor();
  const { edit, move, transpose, typeLength, stepLength } = useNotes();
  const endsWord = () => props.note.syllable.endsWith(' ');
  return (
    <div class="uke-form-rows">
      <span>{t('editor.syllable')}</span>
      <Field name={t('editor.syllable')} value={lyricOf(props.note)} onType={text => edit(editor => setLyric(editor, props.note.id, text))} />
      <span>{t('editor.word_end')}</span>
      <div class="uke-picks" role="group" aria-label={t('editor.word_end')}>
        <For each={[true, false]}>{ends => (
          <button type="button" aria-pressed={endsWord() === ends ? 'true' : 'false'} onClick={() => edit(editor => setWordEnd(editor, ends))}>
            {t(ends ? 'editor.yes' : 'editor.no')}
          </button>
        )}</For>
      </div>
      <span>{t('editor.note_pitch')} <small>{props.note.pitch}</small></span>
      <Field
        name={t('editor.note_pitch')} value={pitchName(props.note.pitch)} hint={t('editor.pitch_hint')} onStep={transpose}
        onType={text => {
          const pitch = pitchOf(text);
          if (pitch === null) session.tell('editor.pitch_hint');
          else transpose(pitch - props.note.pitch);
        }}
      />
      <span>{t('editor.start_beat')}</span>
      <Field
        name={t('editor.start_beat')} value={String(props.note.startBeat)} onStep={move}
        onType={text => {
          const beat = whole(text);
          if (beat !== null) move(beat - props.note.startBeat);
        }}
      />
      <span>{t('editor.length_beats')}</span>
      <Field name={t('editor.length_beats')} value={String(props.note.duration)} onType={typeLength} onStep={stepLength} />
      <Types notes={[props.note]} />
      <Show when={props.note.singer}>{singer => <>
        <span>{t('editor.editing')}</span>
        <b>{singer() === 'both' ? t('editor.tones_both') : say(t, nameOf(namesOf(state().editor), singer() === 2 ? 2 : 1))}</b>
      </>}</Show>
      <Show when={props.note.confidence !== undefined}><span>{t('editor.confidence')}</span><b>{props.note.confidence?.toFixed(2)}</b></Show>
    </div>
  );
}

/** Several notes: what is changed is changed for all of them. */
function ManyNotes(props: { notes: readonly ChartNote[] }) {
  const { t } = useEditor();
  const { move, transpose, typeLength, stepLength } = useNotes();
  const length = () => (props.notes.every(note => note.duration === props.notes[0]!.duration) ? String(props.notes[0]!.duration) : '');
  const steps = (name: string, by: readonly number[], change: (by: number) => void) => (
    <>
      <span>{name}</span>
      <div class="uke-picks" role="group" aria-label={name}>
        <For each={by}>{step => {
          const text = `${step < 0 ? '−' : '+'}${Math.abs(step)}`;
          return <button type="button" aria-label={`${name} ${text}`} onClick={() => change(step)}>{text}</button>;
        }}</For>
      </div>
    </>
  );
  return (
    <div class="uke-form-rows">
      {steps(t('editor.note_pitch'), [-12, -1, 1, 12], transpose)}
      {steps(t('editor.move_beats'), [-4, -1, 1, 4], move)}
      <span>{t('editor.length_beats')}</span>
      <Field name={t('editor.length_beats')} value={length()} placeholder={t('editor.mixed')} onType={typeLength} onStep={stepLength} />
      <Types notes={props.notes} />
    </div>
  );
}

/** Pressed is the kind that all of them have. */
function Types(props: { notes: readonly ChartNote[] }) {
  const { session, t } = useEditor();
  return (
    <>
      <span class="uke-wide">{t('editor.note_type')}</span>
      <div class="uke-picks uke-wide" role="group" aria-label={t('editor.note_type')}>
        <For each={NOTE_TYPES}>{({ type, name }) => (
          <button type="button" aria-pressed={props.notes.every(note => noteTypeOf(note) === type) ? 'true' : 'false'} onClick={() => session.act(setType(type))}>
            {t(name)}
          </button>
        )}</For>
      </div>
    </>
  );
}
