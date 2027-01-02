/** The names of the tracks left of the canvas, each as high as its track there, with what belongs to it. */
import { isDuetChart } from '@uk/chart';
import type { Singer } from '@uk/chart';
import { namesOf, setActiveSinger } from '@uk/editor-model';
import { For, Show, createMemo } from 'solid-js';
import type { JSX } from '@solidjs/web';
import { nameOf } from '../notices.ts';
import { say } from '../texts.ts';
import type { TextKey } from '../texts.ts';
import { isToolShown } from '../tools.ts';
import { FOLDED_PX, areSeparate, musicHeight, switchesOf } from '../tracks.ts';
import type { TrackName } from '../tracks.ts';
import { useEditor } from './context.ts';
import { NamedTool, Tool } from './controls.tsx';
import { Controls } from './toolbar.tsx';
import { VoiceTools } from './voices.tsx';

export function Heads() {
  const { session, state, t } = useEditor();
  const chart = createMemo(() => state().editor.chart);
  const separate = () => areSeparate(state());
  // The same heights as on the canvas
  const rows = () => `var(--uke-ruler) minmax(0, 1fr) var(--uke-lyrics) ${state().waveform || FOLDED_PX}px ${separate() ? `${musicHeight(state().musicShown)}px` : ''}`;
  return (
    <Controls class="uke-heads">
      <div class="uke-heads-rows" style={{ 'grid-template-rows': rows() }}>
        <button type="button" class="uke-tempo" title={t('editor.song_settings')} aria-label={t('editor.song_settings')} onClick={() => session.openInspector('song')}>
          <b>{chart().bpm}</b> BPM · {chart().metronome.numerator}/{chart().metronome.denominator}
        </button>
        <section class="uke-head uke-head-notes" aria-label={t('editor.track_notes')}>
          <b>{t('editor.track_notes')}</b>
          <div class="uke-named-tools"><VoiceTools /><Tones /><Metronome /></div>
          <Singers />
        </section>
        <section class="uke-head" aria-label={t('editor.track_lyrics')}><b>{t('editor.track_lyrics')}</b></section>
        <Show when={separate()} fallback={<OneSound />}>
          <SoundHead track="vocals" name="editor.source_vocals" shown={state().waveform > 0}>
            <Show when={state().has.has('edited')}>
              <Tool
                name={t('editor.edited_heard')} label={t('editor.source_edited')} class="uke-edited" on={state().vocalSource === 'edited'}
                onClick={() => session.setSource(state().vocalSource === 'edited' ? 'vocals' : 'edited')}
              />
            </Show>
          </SoundHead>
          <SoundHead track="music" name={state().hasMusic ? 'editor.track_music' : 'editor.source_original'} shown={state().musicShown}>
            <Show when={!state().hasMusic && state().sound === 'ready'}><span class="uke-none muted" title={t('editor.music_not_alone')}>{t('editor.not_separate')}</span></Show>
          </SoundHead>
        </Show>
      </div>
    </Controls>
  );
}

/** The vocals or the music: mute, solo and what else there is, where the song has it. */
function SoundHead(props: { track: TrackName; name: TextKey; shown: boolean; children?: JSX.Element }) {
  const { session, state, t } = useEditor();
  const has = (what: 'muted' | 'solo') => switchesOf(props.track, state()).includes(what);
  const now = () => state().tracks[props.track];
  const heard = () => (state(), session.isTrackHeard(props.track));
  return (
    <section class={['uke-head', { 'uke-silent': !heard() }]} aria-label={t(props.name)}>
      <div class="uke-head-name">
        <b class="ellipsis">{t(props.name)}</b>
        <Fold track={props.track} name={props.name} shown={props.shown} />
      </div>
      <Show when={props.shown}>
        <div class="uke-switches">
          <Show when={has('muted')}>
            <Tool
              name={t('editor.track_mute', t(props.name))} icon={heard() ? 'volume' : 'muted'} on={now().muted}
              onClick={() => session.switchTrack(props.track, 'muted')}
            />
          </Show>
          <Show when={has('solo')}>
            <Tool name={t('editor.track_solo', t(props.name))} label={<b>S</b>} on={now().solo} onClick={() => session.switchTrack(props.track, 'solo')} />
          </Show>
          {props.children}
        </div>
      </Show>
    </section>
  );
}

function Fold(props: { track: TrackName; name: TextKey; shown: boolean }) {
  const { session, t } = useEditor();
  return (
    <Tool
      name={t(props.shown ? 'editor.track_fold' : 'editor.track_open', t(props.name))} icon={props.shown ? 'down' : 'right'} class="uke-fold"
      onClick={() => session.foldTrack(props.track)}
    />
  );
}

/** The song has no stems, or no sound: that is said, and there is nothing to press but the fold. */
function OneSound() {
  const { state, t } = useEditor();
  const name = (): TextKey => (state().has.has('vocals') ? 'editor.source_vocals' : 'editor.source_original');
  const why = (): TextKey => (!state().has.size ? 'editor.no_sound' : state().has.has('vocals') ? 'editor.only_vocals' : 'editor.only_original');
  return (
    <section class="uke-head uke-one-sound" aria-label={t(name())} title={t(why())}>
      <div class="uke-head-name"><b class="ellipsis">{t(name())}</b><Fold track="vocals" name={name()} shown={state().waveform > 0} /></div>
      <Show when={state().waveform}><span class="uke-none muted">{t(why())}</span></Show>
    </section>
  );
}

function Tones() {
  const { session, state, t } = useEditor();
  const duet = createMemo(() => isDuetChart(state().editor.chart.notes));
  return (
    <NamedTool name={t('editor.tones')} icon="tones" keys="9" on={state().tones} onClick={() => session.toggle('tones')}>
      {duet() && state().tones && (
        <Tool
          name={t('editor.tones_whose')} onClick={() => session.toggle('onlyActiveTones')} class="uke-tones-of"
          label={<span class="ellipsis">{state().onlyActiveTones ? say(t, nameOf(namesOf(state().editor), state().editor.activeSinger)) : t('editor.tones_both')}</span>}
        />
      )}
    </NamedTool>
  );
}

function Metronome() {
  const { session, state, t } = useEditor();
  return (
    <Show when={isToolShown('metronome', state().hidden, state())}>
      <NamedTool name={t('editor.metronome')} icon="metronome" keys="0" on={state().metronome} onClick={() => session.toggle('metronome')} />
    </Show>
  );
}

const BOTH_SINGERS: readonly Singer[] = [1, 2];

/** In a duet: whose notes are edited. */
function Singers() {
  const { session, state, t, theme } = useEditor();
  const duet = createMemo(() => isDuetChart(state().editor.chart.notes));
  const names = createMemo(() => namesOf(state().editor));
  return (
    <Show when={duet()}>
      <div class="uke-singers" role="group" aria-label={t('editor.editing')}>
        <span class="small muted">{t('editor.editing')}</span>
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
    </Show>
  );
}
