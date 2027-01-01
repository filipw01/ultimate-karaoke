import { chartProblems, isDuetChart } from '@uk/chart';
import type { EditorToolId, Singer } from '@uk/chart';
import { namesOf, openDoubts, setActiveSinger } from '@uk/editor-model';
import { WAVEFORM, ZOOM_SLIDER, formatTime } from '@uk/editor-view';
import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';
import { SOURCES, SPEEDS } from '../audio.ts';
import { PROBLEMS, nameOf } from '../notices.ts';
import type { SessionState } from '../session.ts';
import { SOURCE_NAMES, say } from '../texts.ts';
import type { TextKey } from '../texts.ts';
import { isToolShown } from '../tools.ts';
import { useEditor } from './context.ts';
import { Slider, Tool } from './controls.tsx';
import { Icon } from './icon.tsx';
import type { IconName } from './icon.tsx';
import { EditTools } from './tools.tsx';
import { Timing } from './timing.tsx';
import { VoiceTools } from './voices.tsx';

/** The song header and one row per tool group. */
export function Toolbar() {
  return (
    <div class="uke-toolbar">
      <SongRow />
      <ToolRow />
    </div>
  );
}

const SAVING: Readonly<Record<SessionState['saving'], readonly [TextKey, IconName]>> = {
  saved: ['editor.saved', 'saved'], unsaved: ['editor.unsaved', 'sync'], saving: ['editor.saving', 'sync'], failed: ['editor.not_saved', 'error'],
};

function SongRow() {
  const { session, state, t, leave, neighbours } = useEditor();
  const song = createMemo(() => state().editor.song);
  const history = createMemo(() => state().editor.history);
  return (
    <div class="uke-row">
      <Tool name={t('editor.back')} icon="back" onClick={() => leave()} />
      <Show when={neighbours()}>
        {songs => (
          <>
            <Tool name={t('editor.previous_song')} icon="left" disabled={!songs().previous} onClick={() => songs().previous && leave('previous')} />
            <Tool name={t('editor.next_song')} icon="right" disabled={!songs().next} onClick={() => songs().next && leave('next')} />
          </>
        )}
      </Show>
      <span class="uke-song ellipsis">{song().title} <span class="muted">{song().artist}</span></span>
      <span class={['uke-saving', 'small', { muted: state().saving !== 'failed' }]} role="status">
        <Icon name={SAVING[state().saving][1]} class="sm" />{t(SAVING[state().saving][0])}
      </span>
      <Status />
      <span class="uke-gap" />
      <Problems />
      <Tool
        name={t('editor.preview')} label={<span class="uke-caption">{t('editor.preview')}</span>} icon="tv" on={state().panels.preview}
        onClick={() => session.togglePanel('preview')}
      />
      <Tool
        name={t('editor.inspector')} label={<span class="uke-caption">{t('editor.inspector')}</span>} icon="inspector" on={state().panels.inspector}
        onClick={() => session.togglePanel('inspector')}
      />
      <Tool name={t('editor.save')} label={t('editor.save')} onClick={() => session.run({ do: 'save' })} />
      <Tool name={t('editor.undo')} label={<span class="uke-caption">{t('editor.undo')}</span>} icon="undo" keys="Mod+Z" disabled={!history().undo.length} onClick={() => session.run({ do: 'undo' })} />
      <Tool name={t('editor.redo')} label={<span class="uke-caption">{t('editor.redo')}</span>} icon="redo" keys="Mod+Shift+Z" disabled={!history().redo.length} onClick={() => session.run({ do: 'redo' })} />
    </div>
  );
}

/** Draft or done. */
function Status() {
  const { session, state, t, leave, neighbours } = useEditor();
  const [busy, setBusy] = createSignal(false);
  const run = async (change: () => Promise<boolean>, then?: () => void) => {
    if (busy()) return;
    setBusy(true);
    const changed = await change();
    setBusy(false);
    if (changed) then?.();
  };
  return (
    <span class="uke-chip small">
      <Show
        when={state().editor.song.draft}
        fallback={(
          <>
            <span class="muted" title={t('editor.done_hint')}>{t('editor.done')}</span>
            <Tool name={t('editor.mark_draft')} icon="draft" disabled={busy()} onClick={() => void run(() => session.setStatus({ draft: true }))} />
          </>
        )}
      >
        <span class="uke-draft" title={t('editor.draft_hint')}>{t('editor.draft')}</span>
        <Tool name={t('editor.mark_done')} icon="done" label={t('editor.mark_done')} disabled={busy()} onClick={() => void run(() => session.markDone())} />
        <Show when={neighbours()?.next}>
          <Tool
            name={t('editor.done_next')} icon="doneNext" label={t('editor.done_next')} disabled={busy()}
            onClick={() => void run(() => session.markDone(), () => leave('next'))}
          />
        </Show>
      </Show>
    </span>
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
  const isAtDoubt = () => {
    const last = state().editor.lastProblem;
    return !!last && 'doubt' in last && state().editor.doubts.includes(last.doubt);
  };
  return (
    <Show when={problems().length + doubts().length}>
      {count => (
        <span class={['uke-chip', 'small', 'uke-look', { wrong: problems().length > 0 }]}>
          <Tool name={`${t('editor.next_problem')}: ${what()}`} icon="warning" label={count()} onClick={() => session.nextProblem()} />
          <Show when={doubts().length}>
            <Tool name={t('editor.doubt_fine')} icon="done" disabled={!isAtDoubt()} onClick={() => isAtDoubt() && session.dismissDoubt()} />
            <Tool name={t('editor.doubts_fine')} icon="doneNext" onClick={() => session.dismissDoubt({ all: true })} />
          </Show>
        </span>
      )}
    </Show>
  );
}

function ToolRow() {
  const { session, state, t, processAgain } = useEditor();
  const song = createMemo(() => state().editor.song);
  const runs = () => state().playing || state().shuttle !== 0;
  const shown = (id: EditorToolId) => isToolShown(id, state().hidden, state());
  return (
    <>
    <div class="uke-row uke-tools uke-voice">
      <b>{t('editor.tools_pitch')}</b>
      <VoiceTools />
    </div>
    <div class="uke-row uke-tools">
      <b>{t('editor.tools_timing')}</b>
      <Timing />
      <div class="uke-group">
        <Tones />
        <Show when={shown('metronome')}>
          <Tool name={t('editor.metronome')} label={<span class="uke-caption">{t('editor.metronome')}</span>} icon="metronome" keys="0" on={state().metronome} onClick={() => session.toggle('metronome')} />
          <Tool name={t('editor.downbeat')} icon="downbeat" on={state().downbeatPanel} onClick={() => session.toggleDownbeatPanel()} />
        </Show>
      </div>
    </div>
    <div class="uke-row uke-tools uke-files">
      <b>{t('editor.tools_files')}</b>
      <Tool name={t('editor.find')} label={<span class="uke-caption">{t('editor.find')}</span>} icon="search" keys="Mod+F" onClick={() => session.openFind()} />
      <Tool
        name={t('editor.tags')} icon="tags" onClick={() => session.openWindow('tags')}
        label={song().tags.length ? <span class="ellipsis uke-tags">{song().tags.join(', ')}</span> : undefined}
      />
      <Show when={processAgain}>{run => <Tool name={t('editor.process_again')} icon="again" onClick={() => run()()} />}</Show>
      <Show when={isToolShown('duet', state().hidden, state())}><Singers /></Show>
      <div class="uke-group">
        <Show when={shown('txt')}><Tool name={t('editor.text')} label={<span class="uke-caption">{t('editor.text')}</span>} icon="text" onClick={() => session.openWindow('text')} /></Show>
        <Show when={shown('fix')}><Tool name={t('editor.fix_spaces')} label={<span class="uke-caption">{t('editor.fix_spaces')}</span>} icon="spaces" onClick={() => session.openWindow('fixSpaces')} /></Show>
        <Show when={shown('notes')}>
          <Tool
            name={t('editor.notes')} label={<span class="uke-caption">{t('editor.notes')}</span>} icon="notes" class={state().editor.sessionNotes.trim() ? 'uke-has' : ''}
            onClick={() => session.openWindow('notes')}
          />
        </Show>
        <Show when={shown('backup')}><Tool name={t('editor.backups')} label={<span class="uke-caption">{t('editor.backups')}</span>} icon="backup" onClick={() => session.openWindow('backups')} /></Show>
        <Tool name={t('editor.files')} label={<span class="uke-caption">{t('editor.files')}</span>} icon="files" onClick={() => session.openWindow('files')} />
      </div>
    </div>
    <div class="uke-row uke-tools uke-playback">
      <b>{t('editor.tools_playback')}</b>
      <EditTools />
      <div class="uke-group">
        <Show when={shown('jump0')}><Tool name={t('editor.jump_start')} icon="start" onClick={() => session.seek(0)} /></Show>
        <Show when={shown('jumpGap')}>
          <Tool name={t('editor.jump_gap')} icon="gap" onClick={() => session.seek(session.stage.editor.chart.gapMs)} />
        </Show>
        <Tool
          name={t(runs() ? 'editor.pause' : 'editor.play')} icon={runs() ? 'pause' : 'play'} keys="Space" class="uke-play"
          disabled={state().sound !== 'ready'} onClick={() => session.togglePlayback()}
        />
        <Time />
        <Show when={state().shuttle}>{speed => <span class="uke-badge uke-shuttle">{speed() < 0 ? '−' : ''}{Math.abs(speed())}×</span>}</Show>
        <Show when={shown('loop')}>
          <Tool name={t('editor.loop')} icon="loop" keys="R" on={state().editor.loop !== null} onClick={() => session.run({ do: 'toggleLoop' })} />
        </Show>
        <Show when={shown('scrollMode')}>
          <Tool
            name={t('editor.follow')} icon="follow" label={t(state().follow === 'page' ? 'editor.follow_page' : 'editor.follow_steady')}
            onClick={() => session.toggleFollow()}
          />
        </Show>
      </div>
      <Show when={shown('speed')}>
        <div class="segments" role="group" aria-label={t('editor.speed')} title={t('editor.speed')}>
          <For each={SPEEDS}>
            {speed => (
              <button type="button" aria-pressed={state().speed === speed ? 'true' : 'false'} onClick={() => session.setSpeed(speed)}>{speed}×</button>
            )}
          </For>
        </div>
      </Show>
      <Sound />
      <Slider name={t('editor.zoom')} icon="zoom" {...ZOOM_SLIDER} value={state().zoom} onInput={value => session.zoomTo(value)} />
      <Slider
        name={t('editor.waveform')} icon="waveform" min={WAVEFORM.min - WAVEFORM.step} max={WAVEFORM.max} step={WAVEFORM.step}
        value={state().waveform || WAVEFORM.min - WAVEFORM.step} onInput={value => session.setWaveform(value < WAVEFORM.min ? 0 : value)}
      />
      <Tool name={t('editor.help')} label={<span class="uke-caption">{t('editor.help')}</span>} icon="keyboard" onClick={() => session.openWindow('help')} />
      <Tool name={t('editor.layout')} label={<span class="uke-caption">{t('editor.layout')}</span>} icon="tune" onClick={() => session.openWindow('layout')} />
    </div>
    </>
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

function Sound() {
  const { session, state, t } = useEditor();
  return (
    <div class="uke-group">
      <div class="segments" role="group" aria-label={t('editor.source')} title={t('editor.source')}>
        <For each={SOURCES}>
          {source => (
            <button
              type="button" class={{ 'uke-missing': !state().has.has(source) }} aria-pressed={state().source === source ? 'true' : 'false'}
              onClick={() => session.setSource(source)}
            >
              {t(SOURCE_NAMES[source])}
            </button>
          )}
        </For>
      </div>
      <Tool name={t('editor.mute')} icon={state().muted ? 'muted' : 'volume'} on={state().muted} onClick={() => session.toggleMuted()} />
      <Slider name={t('editor.volume')} min={0} max={1} step={0.05} value={state().volume} onInput={value => session.setVolume(value)} />
    </div>
  );
}

function Tones() {
  const { session, state, t } = useEditor();
  const duet = createMemo(() => isDuetChart(state().editor.chart.notes));
  return (
    <>
      <Tool name={t('editor.tones')} icon="tones" keys="9" on={state().tones} onClick={() => session.toggle('tones')} />
      <Show when={duet() && state().tones}>
        <Tool
          name={t('editor.tones_whose')} onClick={() => session.toggle('onlyActiveTones')}
          label={state().onlyActiveTones ? say(t, nameOf(namesOf(state().editor), state().editor.activeSinger)) : t('editor.tones_both')}
        />
      </Show>
    </>
  );
}

const BOTH_SINGERS: readonly Singer[] = [1, 2];

function Singers() {
  const { session, state, t, theme } = useEditor();
  const duet = createMemo(() => isDuetChart(state().editor.chart.notes));
  const names = createMemo(() => namesOf(state().editor));
  return (
    <Show when={duet()} fallback={<Tool name={t('editor.duet_make')} label={t('editor.duet_make')} icon="duet" onClick={() => session.openWindow('duet')} />}>
      <div class="uke-group">
        <span class="small muted">{t('editor.editing')}</span>
        <div class="segments uke-switch-voice" role="group" aria-label={t('editor.editing')}>
          <For each={BOTH_SINGERS}>
            {singer => (
              <button
                type="button" title={say(t, { key: 'editor.edit_singer', args: [nameOf(names(), singer)] })} aria-pressed={state().editor.activeSinger === singer ? 'true' : 'false'}
                onClick={() => session.change(editor => setActiveSinger(editor, singer))}
              >
                <span class="uke-dot" style={{ background: theme().singers[singer] }} /><span class="ellipsis">{say(t, nameOf(names(), singer))}</span>
              </button>
            )}
          </For>
        </div>
        <Tool class="uke-name-voices" name={t('editor.voice_names')} label={t('editor.voice_names')} icon="duet" onClick={() => session.openWindow('duet')} />
      </div>
    </Show>
  );
}
