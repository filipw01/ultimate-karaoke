/** Starting a song from files the user has: a chart with its audio, vocals that are separated already, or audio to write the notes for by hand. */
import type { JSX } from '@solidjs/web';
import type { YouTubeVideo } from '@uk/engine-client';
import { languageChoices } from '@uk/editor/languages';
import { Match, Show, Switch, createMemo, createSignal, createUniqueId, onSettled } from 'solid-js';
import { readChart } from '../chart-file.ts';
import type { ChartFile } from '../chart-file.ts';
import type { CreatorHost } from '../host.ts';
import { namesOf } from '../names.ts';
import type { Names } from '../names.ts';
import { makeSong, openChart, startEmpty } from '../start.ts';
import type { Doing, Mix, Song } from '../start.ts';
import type { Page, TextKey } from '../texts.ts';
import { AroundContext, Dialog, FileButton, Icon, IconButton, Problem, Select, useAround } from './parts.tsx';
import type { Choice, IconName } from './parts.tsx';
import { YouTubeSearch } from './youtube.tsx';

export interface StartSongProps {
  readonly page: Page;
  readonly host: CreatorHost;
  /** The song language to begin with, as a code; the app knows the last one. Left out: the interface's. */
  readonly language?: string | undefined;
  /** Where songs can be saved, as in the app's window to add songs. Left out: where the engine saves them now. */
  readonly folders?: readonly { readonly path: string; readonly label: string }[] | undefined;
  readonly folder?: string | undefined;
  /** The song is there with a chart: open the editor with this project. It has no row in the library yet: that comes once its folder is written. */
  readonly opened: (session: string, names: Names) => void;
  /** The song is in the engine's queue. */
  readonly queued: (session: string, language: string) => void;
  readonly close: () => void;
}

export function StartSong(props: StartSongProps) {
  return <AroundContext value={{ page: props.page, host: props.host }}><Start {...props} /></AroundContext>;
}

const AUDIO = 'audio/*,.mp3,.m4a,.ogg,.opus,.wav,.flac,.aac,.mp4,.webm';
const DOING: Readonly<Record<Doing, TextKey>> = {
  uploading: 'create.doing_upload', downloading: 'create.doing_download', separating: 'create.doing_separate', writing: 'create.doing_write',
};

function Start(props: StartSongProps) {
  const { page, host } = useAround();
  const { t } = page;
  const [chart, setChart] = createSignal<ChartFile | null>(null);
  const [mix, setMix] = createSignal<Mix | null>(null);
  const [vocals, setVocals] = createSignal<File | null>(null);
  const [searches, setSearches] = createSignal(false);
  const [typed, setTyped] = createSignal<Partial<Names>>({});
  /** From the video that was downloaded. */
  const [ofVideo, setOfVideo] = createSignal<Names | null>(null);
  const [language, setLanguage] = createSignal(props.language ?? page.language.split('-')[0]!);
  const [language2, setLanguage2] = createSignal('');
  const [chosenFolder, setFolder] = createSignal<string | null>(null);
  /** The app's also when it came while this was open. */
  const folder = () => chosenFolder() ?? props.folder ?? props.folders?.[0]?.path ?? '';
  const [separate, setSeparate] = createSignal(true);
  const [doing, setDoing] = createSignal<{ readonly text: string; readonly percent: number | null } | null>(null);
  const [problem, setProblem] = createSignal<string | null>(null);
  let work: AbortController | null = null;
  let isGone = false;
  /** The project of a download that is no song yet. Not read from `mix`: what was written there shows only later. */
  let downloaded: string | null = null;

  /** A download that no song came from takes its project with it. */
  const letGo = () => {
    const session = downloaded;
    downloaded = null;
    if (session !== null) void host.ask(engine => engine.deleteSession(session)).catch(() => {});
  };
  const close = () => {
    if (!work) props.close();
  };
  onSettled(() => () => {
    isGone = true;
    work?.abort();
    letGo();
  });

  const names = createMemo((): Names => {
    const now = mix();
    const file = now?.kind === 'file' ? now.file : vocals();
    const guess = ofVideo() ?? (file ? namesOf(file.name) : { artist: '', title: '' });
    return { artist: typed().artist ?? guess.artist, title: typed().title ?? guess.title };
  });
  const hasAudio = () => mix() !== null || vocals() !== null;
  const isNamed = () => names().artist.trim() !== '' && names().title.trim() !== '';
  const canOpen = () => chart()?.isGood === true && hasAudio();
  const canMake = () => !chart() && hasAudio() && isNamed() && (!props.folders || folder() !== '');
  const missing = createMemo((): TextKey | null => {
    if (chart() && !chart()!.isGood) return null;
    if (!hasAudio()) return chart() ? 'create.need_audio_for_chart' : 'create.need_file';
    if (chart()) return null;
    if (!isNamed()) return 'create.need_names';
    return props.folders && !folder() ? 'create.need_folder' : null;
  });

  /** One job at a time; it can be stopped. */
  const run = async (first: string, job: (signal: AbortSignal) => Promise<void>) => {
    if (work) return;
    const now = work = new AbortController();
    setProblem(null);
    setDoing({ text: first, percent: null });
    try {
      await job(now.signal);
    } catch (error) {
      if (!now.signal.aborted) setProblem(host.reason(error));
    } finally {
      work = null;
      setDoing(null);
    }
  };
  const start = (kind: 'chart' | 'make' | 'empty') => run(t('create.doing_upload'), async signal => {
    const progress = (next: Doing, percent: number | null) => setDoing({ text: t(DOING[next]), percent });
    const watch = { signal, progress };
    const audio = { mix: mix(), vocals: vocals() };
    const song: Song = {
      artist: names().artist.trim(), title: names().title.trim(), language: language(), language2: language2() === language() ? '' : language2(),
    };
    if (props.folders && folder()) {
      const settings = await host.ask(engine => engine.getSongSettings());
      if (settings.folder !== folder()) await host.ask(engine => engine.saveSongSettings({ ...settings, folder: folder() }));
    }
    const from = chart();
    const session = kind === 'chart' ? await openChart(host.ask, from!.file, audio, watch)
      : kind === 'make' ? await makeSong(host.ask, audio, song, watch)
      : await startEmpty(host.ask, audio, song, separate() && mix() !== null, watch);
    // The download is the song now
    downloaded = null;
    if (isGone) return;
    props.close();
    if (kind === 'make') props.queued(session, song.language);
    else props.opened(session, kind === 'chart' ? { artist: from!.artist, title: from!.title } : song);
  });

  const takeChart = async (file: File) => {
    setProblem(null);
    const read = await readChart(file).catch(() => null);
    setChart(() => read);
    if (!read) setProblem(t('create.chart_bad'));
  };
  const takeMix = (next: Mix | null) => {
    letGo();
    setOfVideo(null);
    setMix(() => next);
    setSearches(false);
  };
  const download = (url: string) => run(t('create.doing_video'), async signal => {
    const done = await host.ask(engine => engine.downloadYouTubeAudio(url, null, signal, (_, percent) => setDoing({ text: t('create.doing_video'), percent })));
    takeMix({ kind: 'youtube', session: done.session_id, name: done.filename });
    downloaded = done.session_id;
    if (isGone) return letGo();
    setOfVideo({ artist: done.artist, title: done.title });
  });

  const languages = createMemo((): Choice[] => languageChoices(page.language).map(({ code, name }) => ({ value: code, name })));
  const mixName = () => {
    const now = mix();
    return now && (now.kind === 'file' ? now.file.name : now.name);
  };
  return (
    <Dialog
      title={t('create.start')} class="ukc-start" keep={hasAudio() || chart() !== null} close={close}
      foot={(
        <Show
          when={doing()}
          fallback={(
            <>
              <button type="button" class="button plain" onClick={close}>{t('create.cancel')}</button>
              <Show
                when={chart()}
                fallback={(
                  <>
                    <button type="button" class="button" data-do="empty" title={t('create.empty_about')} disabled={!canMake()} onClick={() => void start('empty')}>{t('create.empty')}</button>
                    <button type="button" class="button go" data-do="make" title={t('create.make_about')} disabled={!canMake()} onClick={() => void start('make')}>{t('create.make')}</button>
                  </>
                )}
              >
                <button type="button" class="button go" data-do="chart" disabled={!canOpen()} onClick={() => void start('chart')}>{t('create.open')}</button>
              </Show>
            </>
          )}
        >
          {now => (
            <>
              <span class="ukc-grow ukc-progress" role="status">
                <span class="small">{now().text}</span>
                <progress max={100} value={now().percent ?? undefined} aria-label={now().text} />
              </span>
              <button type="button" class="button stop" onClick={() => work?.abort(new DOMException('Stopped', 'AbortError'))}>{t('create.stop')}</button>
            </>
          )}
        </Show>
      )}
    >
      <p class="small muted">{t('create.start_about')}</p>
      <fieldset class="ukc-fields" disabled={doing() !== null}>
        <Slot
          icon="text" label={t('create.chart')} note={t('create.chart_about')} name={chart()?.file.name ?? null} clear={() => setChart(null)}
          about={chart() && [`${chart()!.artist || '?'} – ${chart()!.title || '?'}`, chart()!.duet && t('create.duet', chart()!.duet!.p1, chart()!.duet!.p2)].filter(Boolean).join(' · ')}
        >
          <FileButton label={t('create.choose_file')} accept=".txt,text/plain" chosen={file => void takeChart(file)} />
        </Slot>
        <Show when={chart() && !chart()!.isGood}><Problem text={t('create.chart_bad')} /></Show>
        <Slot
          icon="volume" label={t('create.mix')} note={t('create.mix_about')} name={mixName()}
          about={mix()?.kind === 'youtube' ? t('create.mix_youtube') : null} clear={() => takeMix(null)}
        >
          <Show when={chart()?.video}>
            {video => (
              <button type="button" class="button" title={t('create.mix_of_chart_about')} onClick={() => void download(`https://www.youtube.com/watch?v=${video()}`)}>
                {t('create.mix_of_chart')}
              </button>
            )}
          </Show>
          <button type="button" class={['button', { on: searches() }]} aria-expanded={searches() ? 'true' : 'false'} onClick={() => setSearches(now => !now)}>{t('create.mix_search')}</button>
          <FileButton label={t('create.choose_file')} accept={AUDIO} chosen={file => takeMix({ kind: 'file', file })} />
        </Slot>
        <Show when={searches() && !mix()}>
          <YouTubeSearch
            page={page} host={host} action={t('create.download')} disabled={doing() !== null}
            words={chart() ? `${chart()!.artist} ${chart()!.title}`.trim() : `${names().artist} ${names().title}`.trim()}
            choose={(video: YouTubeVideo) => void download(video.url)}
          />
        </Show>
        <Slot icon="mic" label={t('create.vocals')} note={t('create.vocals_about')} name={vocals()?.name ?? null} clear={() => setVocals(null)}>
          <FileButton label={t('create.choose_file')} accept={AUDIO} chosen={file => setVocals(() => file)} />
        </Slot>
        <Switch>
          <Match when={chart()}><p class="small muted">{t('create.chart_copy')}</p></Match>
          <Match when={hasAudio()}>
            <div class="ukc-names">
              <Field name={t('create.artist')} value={names().artist} change={artist => setTyped(now => ({ ...now, artist }))} />
              <Field name={t('create.title')} value={names().title} change={title => setTyped(now => ({ ...now, title }))} />
            </div>
            <Select name={t('create.language')} value={language()} choices={languages()} change={setLanguage} />
            <Select name={t('create.language2')} value={language2()} choices={[{ value: '', name: t('create.language_none') }, ...languages()]} change={setLanguage2} />
            <Show when={mix() && !vocals()}>
              <label class="ukc-check small">
                <input type="checkbox" checked={separate()} onChange={event => setSeparate(event.currentTarget.checked)} />
                {t('create.separate')}
              </label>
            </Show>
          </Match>
        </Switch>
        <Show when={(props.folders?.length ?? 0) > 1 && props.folders}>
          {folders => <Select name={t('create.folder')} value={folder()} choices={folders().map(({ path, label }) => ({ value: path, name: label }))} change={setFolder} />}
        </Show>
      </fieldset>
      <Show when={!doing() && missing()}>{key => <p class="small muted">{t(key())}</p>}</Show>
      <Problem text={problem()} />
    </Dialog>
  );
}

/** One file: what it is for and the ways to get it, or its name. */
function Slot(props: {
  icon: IconName; label: string; note: string; name: string | null; about?: string | null; clear: () => void; children: JSX.Element;
}) {
  const { page: { t } } = useAround();
  return (
    <section class={['ukc-slot', { filled: props.name !== null }]} aria-label={props.label}>
      <Icon name={props.icon} />
      <span class="ukc-two ukc-grow">
        <span class="ellipsis" title={props.name ?? undefined}>{props.name ?? props.label}</span>
        <span class="small muted">{props.name === null ? props.note : props.about || props.label}</span>
      </span>
      <Show when={props.name !== null} fallback={props.children}>
        <IconButton name={t('create.take_away', props.label)} icon="close" onClick={() => props.clear()} />
      </Show>
    </section>
  );
}

function Field(props: { name: string; value: string; change: (value: string) => void }) {
  const id = createUniqueId();
  return (
    <div class="ukc-field">
      <label class="small muted" for={id}>{props.name}</label>
      <input id={id} class="text" spellcheck={false} value={props.value} onInput={event => props.change(event.currentTarget.value)} />
    </div>
  );
}
