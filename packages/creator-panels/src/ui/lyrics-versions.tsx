/** LRCLIB has several versions of many songs' lyrics: look them up, read them, take one. */
import type { LyricsMatch, LyricsSearch } from '@uk/engine-client';
import { minutes } from '@uk/editor/video-preview';
import { For, Show, createMemo, createSignal, createUniqueId, onSettled } from 'solid-js';
import type { CreatorHost } from '../host.ts';
import type { Page } from '../texts.ts';
import { AroundContext, Dialog, Problem, createRun, useAround } from './parts.tsx';

export type LyricsVersion = LyricsSearch['candidates'][number];

export interface LyricsVersionsProps {
  readonly page: Page;
  readonly host: CreatorHost;
  /** The song's project: then each version's length is compared with the song's. */
  readonly session: string | null;
  readonly artist: string;
  readonly title: string;
  /** `lyrics_match` of the queue's item: which version the song has now, and which song was asked for. */
  readonly match?: LyricsMatch | null | undefined;
  /** What happens next, for example that the notes are made again. Stands above the buttons. */
  readonly note?: string | undefined;
  /** The window closes once this is done. What it rejects with is told in the window. */
  readonly use: (version: LyricsVersion) => void | Promise<void>;
  readonly close: () => void;
}

export function LyricsVersions(props: LyricsVersionsProps) {
  return <AroundContext value={{ page: props.page, host: props.host }}><Versions {...props} /></AroundContext>;
}

function Versions(props: LyricsVersionsProps) {
  const { page: { t }, host } = useAround();
  const { busy, problem, run } = createRun();
  const [artist, setArtist] = createSignal(props.artist);
  const [title, setTitle] = createSignal(props.title);
  const [answer, setAnswer] = createSignal<LyricsSearch | null>(null);
  const [picked, setPicked] = createSignal<number | null>(null);
  const name = createUniqueId();

  const inUse = () => props.match?.found.id ?? null;
  const versions = () => answer()?.candidates ?? [];
  const shown = createMemo(() => versions().find(one => one.id !== null && one.id === picked()) ?? null);
  const canSearch = () => artist().trim() !== '' && title().trim() !== '' && !busy();
  const search = () => run(async () => {
    setAnswer(null);
    setPicked(null);
    const found = await host.ask(engine => engine.searchLyricsOnline(props.session, artist().trim(), title().trim()));
    setAnswer(() => found);
    const now = found.candidates.find(one => one.id === inUse()) ?? (found.found ? found.candidates.find(one => one.id === found.id) : undefined);
    setPicked(now?.id ?? null);
  });
  const use = () => run(async () => {
    const version = shown();
    if (!version) return;
    await props.use(version);
    props.close();
  });
  onSettled(() => {
    if (canSearch()) void search();
  });

  const isOther = () => props.match && !(props.match.same_artist && props.match.same_title);
  return (
    <Dialog
      title={t('create.lyrics')} class="ukc-wide" close={() => props.close()}
      foot={(
        <>
          <span class="ukc-grow small muted">{props.note}</span>
          <button type="button" class="button plain" onClick={() => props.close()}>{t('create.cancel')}</button>
          <button type="button" class="button go" disabled={busy() || !shown()?.text.trim() || shown()?.id === inUse()} onClick={() => void use()}>{t('create.lyrics_use')}</button>
        </>
      )}
    >
      <Show when={isOther() && props.match}>
        {match => (
          <p class="small ukc-warn">
            {t('create.lyrics_other', `${match().found.artist} – ${match().found.title}`, `${match().asked.artist} – ${match().asked.title}`)}
          </p>
        )}
      </Show>
      <form
        class="ukc-row ukc-asked" onSubmit={event => {
          event.preventDefault();
          if (canSearch()) void search();
        }}
      >
        <label class="ukc-field ukc-grow">
          <span class="small muted">{t('create.artist')}</span>
          <input class="text" spellcheck={false} value={artist()} onInput={event => setArtist(event.currentTarget.value)} />
        </label>
        <label class="ukc-field ukc-grow">
          <span class="small muted">{t('create.title')}</span>
          <input class="text" spellcheck={false} value={title()} onInput={event => setTitle(event.currentTarget.value)} />
        </label>
        <button class="button" disabled={!canSearch()}>{t('create.lyrics_search')}</button>
      </form>
      <p class="small muted">{t('create.lyrics_only_search')}</p>
      <Problem text={problem()} />
      <div class="ukc-versions">
        <div class="ukc-list" role="radiogroup" aria-label={t('create.lyrics')} aria-busy={busy() ? 'true' : 'false'}>
          <Show when={answer()} fallback={<p class="muted" role="status">{busy() ? t('create.lyrics_asking') : ''}</p>}>
            {found => (
              <>
                <Show when={!found().found}>
                  <p class="small muted">{t(versions().length ? 'create.lyrics_closest' : 'create.lyrics_none')}</p>
                </Show>
                <For each={versions()} keyed={one => one.id}>
                  {one => (
                    <label class={['ukc-version', { on: one().id === picked() }]}>
                      <input type="radio" name={name} checked={one().id === picked()} onChange={() => setPicked(one().id)} />
                      <span class="ukc-two ukc-grow">
                        <span>{one().artist} – {one().track}</span>
                        <span class="small muted">{[
                          one().album, one().duration === null ? '' : minutes(one().duration!), t('create.lyrics_lines', one().lines), one().synced ? t('create.lyrics_synced') : '',
                        ].filter(Boolean).join(' · ')}</span>
                        <span class="ukc-marks small">
                          <Show when={one().id === inUse()}><span class="ukc-mark good">{t('create.lyrics_now')}</span></Show>
                          <Show when={one().length_match === true}><span class="ukc-mark good">{t('create.lyrics_same_length')}</span></Show>
                          <Show when={one().length_match === false}>
                            <span class="ukc-mark bad">{t('create.lyrics_other_length', minutes(found().song_duration ?? 0))}</span>
                          </Show>
                        </span>
                      </span>
                    </label>
                  )}
                </For>
              </>
            )}
          </Show>
        </div>
        <div class="ukc-words" tabindex={0} role="region" aria-label={t('create.lyrics_words')}>
          <Show when={shown()} fallback={<p class="muted">{versions().length ? t('create.lyrics_pick') : ''}</p>}>{one => <pre>{one().text}</pre>}</Show>
        </div>
      </div>
    </Dialog>
  );
}
