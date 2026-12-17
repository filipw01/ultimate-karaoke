/** Videos found on YouTube. Each can be seen and heard before it is chosen: the app plays it, below the page. */
import type { YouTubeVideo } from '@uk/engine-client';
import { VideoPreviewer, minutes } from '@uk/editor/video-preview';
import { youTubeId } from '@uk/editor/youtube';
import { For, Show, createSignal, createUniqueId, onSettled } from 'solid-js';
import type { CreatorHost } from '../host.ts';
import type { Page } from '../texts.ts';
import { AroundContext, Icon, IconButton, Problem, createRun, useAround } from './parts.tsx';

export interface YouTubeResultsProps {
  readonly page: Page;
  readonly host: CreatorHost;
  readonly videos: readonly YouTubeVideo[];
  /** What the button of each does, for example "Download". Left out: "Choose". */
  readonly action?: string | undefined;
  readonly disabled?: boolean | undefined;
  readonly choose: (video: YouTubeVideo) => void;
}

/** The list alone, for an app that has its own search field. */
export function YouTubeResults(props: YouTubeResultsProps) {
  return <AroundContext value={{ page: props.page, host: props.host }}><Results {...props} /></AroundContext>;
}

function Results(props: Omit<YouTubeResultsProps, 'page' | 'host'>) {
  const { page: { t }, host } = useAround();
  const [shown, setShown] = createSignal<string | null>(null);
  const at = () => props.videos.findIndex(video => video.url === shown());
  const choose = (video: YouTubeVideo) => {
    setShown(null);
    props.choose(video);
  };
  const action = () => props.action ?? t('create.choose');
  return (
    <>
      <Show when={props.videos.length} fallback={<p class="muted">{t('create.youtube_none')}</p>}>
        <ul class="ukc-videos">
          <For each={props.videos} keyed={video => video.url}>
            {video => (
              <li>
                <Show when={host.videoPreview && youTubeId(video().url)} fallback={<img class="ukc-poster" src={video().thumbnail} alt="" loading="lazy" />}>
                  <button
                    type="button" class="ukc-poster" title={t('editor.video_preview')} aria-label={`${t('editor.video_preview')}: ${video().title}`}
                    onClick={() => setShown(video().url)}
                  >
                    <img src={video().thumbnail} alt="" loading="lazy" />
                    <Icon name="play" />
                  </button>
                </Show>
                <span class="ukc-two">
                  <span class="ellipsis" title={video().title}>{video().title}</span>
                  <span class="small muted ellipsis">{video().channel}</span>
                </span>
                <span class="small muted">{video().duration === null ? '' : minutes(video().duration!)}</span>
                <button type="button" class="button" disabled={!!props.disabled} aria-label={`${action()}: ${video().title}`} onClick={() => choose(video())}>
                  {action()}
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={props.videos[at()]}>
        {video => (
          <PreviewWindow
            video={video()} action={action()} disabled={!!props.disabled} choose={() => choose(video())} close={() => setShown(null)}
            before={at() > 0 ? () => setShown(props.videos[at() - 1]!.url) : null}
            after={at() < props.videos.length - 1 ? () => setShown(props.videos[at() + 1]!.url) : null}
          />
        )}
      </Show>
    </>
  );
}

/** It has the classes of the editor's windows with a preview, and takes the place of the window it was opened from (style.css): nothing may
 * lie between the picture and the eye. */
function PreviewWindow(props: {
  video: YouTubeVideo; action: string; disabled: boolean; choose: () => void; close: () => void; before: (() => void) | null; after: (() => void) | null;
}) {
  const { page: { t }, host } = useAround();
  let dialog!: HTMLDialogElement;
  let title!: HTMLSpanElement;
  onSettled(() => {
    const before = document.activeElement;
    dialog.showModal();
    title.focus();
    return () => {
      dialog.close();
      if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
    };
  });
  return (
    <dialog
      ref={el => (dialog = el)} class="uke-dialog ukc-preview" aria-label={t('editor.video_preview')}
      onCancel={event => {
        event.preventDefault();
        props.close();
      }}
      onPointerDown={event => event.target === event.currentTarget && props.close()}
      onKeyDown={event => event.stopPropagation()}
    >
      <div class="head">
        <span class="title ellipsis" tabindex={-1} ref={el => (title = el)}>{t('editor.video_preview')}</span>
      </div>
      <Show when={props.video.url} keyed>
        {url => <VideoPreviewer video={{ id: youTubeId(url)!, title: props.video.title }} host={host.videoPreview!} t={t} close={() => props.close()} />}
      </Show>
      <div class="ukc-foot">
        <IconButton name={t('create.youtube_before')} icon="left" disabled={!props.before} onClick={() => props.before?.()} />
        <IconButton name={t('create.youtube_after')} icon="right" disabled={!props.after} onClick={() => props.after?.()} />
        <span class="small muted ellipsis ukc-grow">{props.video.channel}</span>
        <Show when={host.openLink}>
          <button
            type="button" class="button plain"
            onClick={() => {
              host.openLink!(props.video.url);
              props.close();
            }}
          >
            {t('create.youtube_open')}
          </button>
        </Show>
        <button type="button" class="button go" disabled={props.disabled} onClick={() => props.choose()}>{props.action}</button>
      </div>
    </dialog>
  );
}

export interface YouTubeSearchProps extends Omit<YouTubeResultsProps, 'videos'> {
  /** What is in the field at first. */
  readonly words?: string | undefined;
}

/** A search field and what it finds. A link in the field is chosen as it is. */
export function YouTubeSearch(props: YouTubeSearchProps) {
  return <AroundContext value={{ page: props.page, host: props.host }}><Search {...props} /></AroundContext>;
}

function Search(props: YouTubeSearchProps) {
  const { page: { t }, host } = useAround();
  const id = createUniqueId();
  const [words, setWords] = createSignal(props.words ?? '');
  const [found, setFound] = createSignal<readonly YouTubeVideo[] | null>(null);
  const { busy, problem, run } = createRun();
  const isLink = () => /^https?:\/\//i.test(words().trim()) && youTubeId(words()) !== null;
  const go = async () => {
    const asked = words().trim();
    if (!asked || props.disabled) return;
    if (isLink()) return props.choose(linkOf(asked));
    const answer = await run(() => host.ask(engine => engine.searchYouTube(asked)));
    // Another search may be in the field by now
    if (answer && words().trim() === asked) setFound(answer.results);
  };
  return (
    <div class="ukc-search">
      <div class="ukc-row">
        <input
          id={id} class="text ukc-grow" value={words()} placeholder={t('create.youtube_words')} aria-label={t('create.youtube_words')} spellcheck={false}
          disabled={!!props.disabled}
          onInput={event => {
            setWords(event.currentTarget.value);
            setFound(null);
          }}
          onKeyDown={event => {
            if (event.key !== 'Enter' || event.isComposing) return;
            event.preventDefault();
            void go();
          }}
        />
        <button type="button" class="button" disabled={busy() || !!props.disabled || !words().trim()} onClick={() => void go()}>
          {busy() ? t('create.youtube_searching') : isLink() ? props.action ?? t('create.choose') : t('create.youtube_search')}
        </button>
      </div>
      <Problem text={problem()} />
      <Show when={found()}>
        {videos => <Results videos={videos()} action={props.action} disabled={props.disabled} choose={props.choose} />}
      </Show>
      <p class="small muted">{t('create.youtube_rights')}</p>
    </div>
  );
}

/** A link somebody typed: its name is known once it is downloaded. */
const linkOf = (url: string): YouTubeVideo => ({ url, title: url, channel: '', duration: null, song: { artist: '', title: '' }, thumbnail: '' });
