import { For, Show, createEffect, createMemo, createSignal, onCleanup, untrack } from 'solid-js';
import type { TextKey } from '../texts.ts';
import { usePage, useRun } from '../ui/context.tsx';
import { fades } from '../ui/fades.ts';
import { Icon } from '../ui/icon.tsx';
import { Question } from '../ui/question.tsx';
import { Art } from './art.tsx';
import { sourceOf } from './host.ts';
import type { SongDetails, SongRow } from './host.ts';
import type { Named, PlaceHost } from './place-host.ts';
import { parts } from './singers.ts';
import { SingersChoice } from './singers-choice.tsx';
import { lyricsOf } from './words.ts';

const TABS = [['words', 'songs.words'], ['numbers', 'songs.numbers'], ['file', 'songs.file']] as const;
type Tab = (typeof TABS)[number][0];

const FILES = {
  Audio: 'details.field_audio', Vocals: 'book.vocals', Instrumental: 'book.instrumental', Video: 'details.field_video',
  Cover: 'details.field_cover', Background: 'details.field_background', Chart: 'book.chart_file',
} as const satisfies Record<SongDetails['files'][number]['kind'], TextKey>;

const minutes = (sec: number) => `${Math.floor(sec / 60)}:${String(Math.floor(sec % 60)).padStart(2, '0')}`;

export interface SongPageProps {
  readonly host: PlaceHost;
  readonly song: SongRow;
  readonly isSurprise: boolean;
  readonly back: () => void;
  readonly another: (id: string) => void;
  /** It was added and is wanted: the list, with it opened under "Tonight". */
  readonly queued: () => void;
}

/** One song: hear it, choose who sings, add it; its words, its numbers and its file. */
export function SongPage(props: SongPageProps) {
  const { t } = usePage();
  const run = useRun();
  const h = props.host;
  const [more, setMore] = createSignal<SongDetails | null | undefined>(undefined);
  const [looked, lookAgain] = createSignal(0);
  const [tab, setTab] = createSignal<Tab>('words');
  const newSingers = () => {
    const people = h.people();
    const names = untrack(() => h.party().newSongsFor.map(id => h.playerName(id)));
    return props.song.isDuet ? [] : people.filter(one => names.includes(one.name)).map(({ who }): Named => ({ who }));
  };
  const [singers, setSingers] = createSignal<readonly Named[]>(untrack(newSingers));
  const [added, setAdded] = createSignal(false);
  const [asks, setAsks] = createSignal(false);
  let add!: HTMLButtonElement;
  const id = createMemo(() => props.song.id);
  createEffect(
    () => [id(), looked()] as const,
    ([song]) => {
      let isWanted = true;
      run(async () => {
        const details = await h.songDetails(song);
        if (isWanted) setMore(() => details);
      });
      return () => void (isWanted = false);
    },
  );
  // Another song in the same place: "Another one"
  createEffect(id, () => {
    setMore(undefined);
    setAdded(false);
    setSingers(untrack(newSingers));
    h.stopListening();
  }, { defer: true });
  createEffect(() => true, () => void queueMicrotask(() => add.focus({ preventScroll: true })));
  // Later: a cleanup may not write what is watched
  onCleanup(() => queueMicrotask(() => h.stopListening()));

  const song = () => more()?.song ?? props.song;
  const mark = () => h.markOf(props.song.id);
  const isAway = () => sourceOf(h, props.song)?.available === false;
  const facts = () => [props.isSurprise && t('songs.a_surprise'), song().year, song().language, song().genre, song().isDuet && t('songs.duet')].filter(Boolean).join(' · ');
  const put = () => {
    if (added()) return props.queued();
    run(async () => {
      await h.addSong(props.song.id, singers());
      setAdded(true);
    });
  };
  const sing = () => run(async () => void (await h.singNow(props.song.id, singers())));
  const marks = [['favourite', 'heart', 'details.favourite'], ['broken', 'warning', 'details.broken'], ['blacklisted', 'block', 'details.blacklist']] as const;
  const title = () => song().title;

  return (
    <div class="ukp-song-page">
      <header>
        <Art host={h} song={props.song} stands />
        <div class="ukp-song-names">
          <span class="ukp-label">{facts()}</span>
          <h2 class={{ long: title().length > 28, longer: title().length > 60 }}>{title()}</h2>
          <p class="ukp-artist">{song().artist}</p>
          <div class="ukp-pills">
            <For each={marks}>
              {([key, icon, label]) => (
                <button type="button" class="ukp-pill" data-do={key} aria-pressed={mark()[key] ? 'true' : 'false'} onClick={() => run(async () => void (await h.changeMark(props.song.id, { [key]: !mark()[key] })))}>
                  <Icon name={icon} />{t(label)}
                </button>
              )}
            </For>
            <Show when={mark().broken || mark().note}>
              <input
                class="ukp-name ukp-note" data-do="note" aria-label={t('songs.what_is_wrong')} placeholder={t('songs.what_is_wrong')} title={t('details.what_wrong_e_g')} value={mark().note}
                onKeyDown={event => event.key === 'Enter' && event.currentTarget.blur()}
                onChange={event => {
                  const note = event.currentTarget.value;
                  run(async () => void (await h.changeMark(props.song.id, { note })));
                }}
              />
            </Show>
          </div>
        </div>
        <div class="ukp-ways">
          <button type="button" class="ukp-pill" data-do="all-songs" onClick={() => props.back()}><Icon name="back" />{t('songs.all_songs')}</button>
          <Show when={props.isSurprise}>
            <button
              type="button" class="ukp-pill" data-do="another" onClick={() => {
                const next = h.anySong(props.song.id);
                if (next) props.another(next);
              }}
            >
              <Icon name="dice" />{t('songs.another')}
            </button>
          </Show>
          <Show when={props.song.chart}>
            <button type="button" class="ukp-pill" data-do="edit" onClick={() => run(async () => void (await h.edit(props.song)))}><Icon name="edit" />{t('songs.edit')}</button>
          </Show>
        </div>
      </header>
      <div class="ukp-song-body">
        <div class="ukp-song-left">
          <Listen host={h} song={props.song} chorusSec={more()?.chorusSec ?? undefined} disabled={isAway()} />
          <section class="ukp-card ukp-singing">
            <Show when={!song().isDuet}><span class="ukp-label">{t('party.who_sings')}</span></Show>
            <div class={['ukp-choice', { many: props.song.isDuet && h.people().length > 4 }]} ref={fades}>
              <SingersChoice
                host={h} isDuet={props.song.isDuet} voiceNames={[more()?.voice1, more()?.voice2]} chosen={singers()}
                choose={next => {
                  setAdded(false);
                  setSingers(next);
                }}
              />
            </div>
          </section>
          <div class="ukp-pills">
            <button type="button" class="ukp-pill ukp-big on" data-do={added() ? 'added' : 'add'} ref={el => (add = el)} disabled={isAway()} onClick={put}>
              <Icon name={added() ? 'check' : 'plus'} />{t(added() ? 'songs.added' : 'songs.add')}
            </button>
            <button type="button" class="ukp-pill ukp-big" data-do="sing-now" disabled={isAway()} onClick={() => (mark().broken || mark().blacklisted ? setAsks(true) : sing())}>{t('songs.sing_now')}</button>
          </div>
          <Show when={isAway()}><p class="ukp-bad">{t('library.source_not_connected', sourceOf(h, props.song)?.label ?? '')}</p></Show>
        </div>
        <section class="ukp-card ukp-tabs">
          <div class="ukp-pills" role="tablist">
            <For each={TABS}>
              {([key, label]) => <button type="button" role="tab" class="ukp-pill ukp-quiet" data-tab={key} aria-selected={tab() === key ? 'true' : 'false'} onClick={() => setTab(key)}>{t(label)}</button>}
            </For>
          </div>
          <Show when={tab() === 'words'}><Words more={more()} /></Show>
          <Show when={tab() === 'numbers'}><Numbers host={h} song={song()} more={more()} /></Show>
          <Show when={tab() === 'file'}><File host={h} song={props.song} more={more()} restored={() => lookAgain(n => n + 1)} /></Show>
        </section>
      </div>
      <Show when={asks()}>
        <Question
          title={t(mark().blacklisted ? 'songs.sing_blacklisted' : 'songs.sing_broken', title())} about={mark().note || undefined} no={t('songs.not_now')} yes={t('songs.sing_anyway')} harmless
          close={() => setAsks(false)} act={sing}
        />
      </Show>
    </div>
  );
}

const STEP_SEC = 5;

function Listen(props: { host: PlaceHost; song: SongRow; chorusSec: number | undefined; disabled: boolean }) {
  const { t } = usePage();
  const run = useRun();
  const h = props.host;
  const now = () => {
    const heard = h.listening();
    return heard?.id === props.song.id ? heard : undefined;
  };
  const [at, setAt] = createSignal(0);
  // The core's clock says where the song is; this only draws it
  createEffect(now, heard => {
    setAt(heard?.positionSec() ?? 0);
    if (!heard?.isPlaying) return;
    const timer = setInterval(() => setAt(heard.positionSec()), 200);
    return () => clearInterval(timer);
  });
  const length = () => now()?.lengthSec ?? 0;
  const share = () => (length() ? Math.min(1, at() / length()) : 0);
  const playFrom = (sec: number) => {
    if (now() && !now()!.isLoading) {
      h.seek(sec);
      if (!now()!.isPlaying) h.pauseOrPlay();
    } else run(() => h.listen(props.song.id, sec));
  };
  const seek = (sec: number) => {
    const to = Math.max(0, Math.min(length() - 1, sec));
    setAt(to);
    h.seek(to);
  };
  const isPlaying = () => !!now()?.isPlaying;
  return (
    <section class="ukp-card ukp-listen">
      <button
        type="button" class="ukp-round" data-do="listen" aria-label={t(isPlaying() ? 'songs.pause' : 'songs.listen')} aria-busy={now()?.isLoading ? 'true' : undefined} disabled={props.disabled}
        onClick={() => (now()?.isLoading ? h.stopListening() : now() ? h.pauseOrPlay() : playFrom(0))}
      >
        <Icon name={isPlaying() || now()?.isLoading ? 'pause' : 'play'} />
      </button>
      <div
        class="ukp-slide" role="slider" tabindex={length() ? 0 : -1} aria-label={t('songs.place')} aria-valuemin={0} aria-valuemax={Math.round(length())} aria-valuenow={Math.round(at())} aria-valuetext={minutes(at())}
        style={{ '--at': `${share() * 100}%` }}
        onPointerDown={event => {
          if (!length()) return;
          const { left, width } = event.currentTarget.getBoundingClientRect();
          seek(((event.clientX - left) / width) * length());
        }}
        onKeyDown={event => {
          const by = ({ ArrowLeft: -STEP_SEC, ArrowRight: STEP_SEC, PageDown: 30, PageUp: -30 } as Record<string, number>)[event.key];
          if (!by || !length()) return;
          event.preventDefault();
          seek(at() + by);
        }}
      >
        <i /><u />
      </div>
      <span class="ukp-time">{now()?.isLoading ? t('details.loading') : length() ? `${minutes(at())} / ${minutes(length())}` : ''}</span>
      <Show when={props.chorusSec !== undefined}>
        <button type="button" class="ukp-pill" data-do="chorus" disabled={props.disabled} onClick={() => playFrom(props.chorusSec!)}>{t('songs.chorus')}</button>
      </Show>
    </section>
  );
}

function Words(props: { more: SongDetails | null | undefined }) {
  const { t } = usePage();
  const [raw, setRaw] = createSignal(false);
  const voices = createMemo(() => lyricsOf(props.more?.text ?? ''));
  const names = () => parts(t, props.more?.voice1, props.more?.voice2);
  return (
    <>
      <div class="ukp-scrolls" data-scrolls tabindex={0} ref={fades} aria-label={t('songs.words')}>
        <Show when={props.more} fallback={<p class="ukp-soft">{props.more === undefined ? t('details.loading') : ''}</p>}>
          {more => (
            <Show when={!raw()} fallback={<pre>{more().text}</pre>}>
              <Show when={voices().length} fallback={<p class="ukp-soft">{more().textError ?? t('songs.no_words')}</p>}>
                <For each={voices()}>
                  {(lines, i) => (
                    <>
                      <Show when={voices().length > 1}><span class="ukp-label">{names()[i()] ?? ''}</span></Show>
                      <For each={lines}>{line => <p>{line}</p>}</For>
                    </>
                  )}
                </For>
              </Show>
            </Show>
          )}
        </Show>
      </div>
      <Show when={props.more?.text}>
        <div class="ukp-pills"><button type="button" class="ukp-pill" data-do="raw" aria-pressed={raw() ? 'true' : 'false'} onClick={() => setRaw(now => !now)}>{t('songs.as_file')}</button></div>
      </Show>
    </>
  );
}

function Fields(props: { of: readonly (readonly [TextKey, string | number | null | undefined])[] }) {
  const { t } = usePage();
  return (
    <dl>
      <For each={props.of.filter(([, value]) => value != null && value !== '')}>{([label, value]) => <><dt>{t(label)}</dt><dd>{value}</dd></>}</For>
    </dl>
  );
}

function Numbers(props: { host: PlaceHost; song: SongRow; more: SongDetails | null | undefined }) {
  const { t } = usePage();
  const rating = () => props.host.numbers().ratings[props.song.id];
  const plays = () => props.host.numbers().plays[props.song.id] ?? 0;
  const notes = () => props.more?.notes;
  const stars = (value: number | null | undefined) => (value ? <><i>★</i> {t('songs.stars', value)}</> : '–');
  return (
    <div class="ukp-scrolls" data-scrolls tabindex={0} ref={fades}>
      <div class="ukp-stats">
        <div><b>{stars(rating()?.liked)}</b><small>{t('songs.how_liked', rating()?.count ?? 0)}</small></div>
        <div><b>{stars(rating()?.accuracy)}</b><small>{t('songs.how_fits')}</small></div>
        <div><b>{plays()}×</b><small>{t('songs.how_sung')}</small></div>
      </div>
      <Show when={notes()}>
        {n => (
          <Fields
            of={[
              ['details.field_singing_ends', minutes(n().singingEndsSec)], ['details.field_phrases_notes', `${n().phrases} / ${n().notes}`],
              ['songs.golden_notes', `${Math.round(n().goldenShare * 100)} %`], ['songs.from_to', n().lowest && n().highest ? `${n().lowest} – ${n().highest}` : null],
              ['songs.rap_freestyle', `${n().rapNotes} / ${n().freestyleNotes}`], ['column_name.Bpm', props.song.bpm ? Math.round(props.song.bpm) : null],
            ]}
          />
        )}
      </Show>
    </div>
  );
}

function File(props: { host: PlaceHost; song: SongRow; more: SongDetails | null | undefined; restored: () => void }) {
  const { t } = usePage();
  const run = useRun();
  const h = props.host;
  const song = () => props.more?.song ?? props.song;
  const failure = () => h.failures().get(props.song.id);
  /** What loading said already is not said twice. */
  const problems = () => props.more?.problems.filter(problem => !failure()?.reason.includes(problem)) ?? [];
  const usdb = () => ['★'.repeat(song().stars ?? 0), props.more?.usdbViews].filter(Boolean).join(' · ');
  const [copied, setCopied] = createSignal(false);
  return (
    <>
      <div class="ukp-scrolls" data-scrolls tabindex={0} ref={fades}>
        <div class="ukp-file">
          <Fields
            of={[
              ['column_name.Edition', song().edition], ['column_name.Creator', song().creator], ['column_name.Tags', song().tags], ['songs.on_usdb', usdb()],
              ['details.field_usdb_id', props.more?.usdbId], ['book.youtube', props.more?.youtubeId], ['column_name.Source', sourceOf(h, props.song)?.label ?? props.song.sourceId],
              ['details.field_comment', props.more?.comment],
            ]}
          />
          <dl>
            <For each={props.more?.files ?? []}>{file => <><dt>{t(FILES[file.kind])}</dt><dd class={{ 'ukp-bad': !file.exists }}>{file.exists ? '✓' : '✗'} {file.name}</dd></>}</For>
            <dt>{t('songs.problems')}</dt>
            <dd>
              <Show when={failure()}>{why => <p class="ukp-bad">{t('details.load_failed', why().atMs, why().reason)}</p>}</Show>
              <For each={problems()}>{problem => <p>{problem}</p>}</For>
              <Show when={props.more?.textError}>{why => <p>{why()}</p>}</Show>
              <Show when={props.more && !failure() && !problems().length && !props.more.textError}>{t('songs.no_problems')}</Show>
            </dd>
          </dl>
        </div>
        <Show when={h.versions}>{versions => versions()(props.song, props.restored)}</Show>
      </div>
      <div class="ukp-pills">
        <Show when={props.song.chart}><button type="button" class="ukp-pill" data-do="folder" onClick={() => run(async () => void (await h.showSongInFolder(props.song.id)))}>{t('app.show_in_folder')}</button></Show>
        <Show when={props.more?.text}>
          {text => (
            <button
              type="button" class="ukp-pill" data-do="copy" onClick={() => run(async () => {
                await navigator.clipboard.writeText(text());
                setCopied(true);
                setTimeout(() => setCopied(false), 1500);
              })}
            >
              {t(copied() ? 'songs.copied' : 'songs.copy')}
            </button>
          )}
        </Show>
        <Show when={props.more?.usdbId || props.song.sourceId === 'usdb'}><button type="button" class="ukp-pill" data-do="usdb" onClick={() => run(async () => void (await h.openSongOnUsdb(props.song.id)))}>USDB</button></Show>
        <Show when={props.more?.youtubeId}><button type="button" class="ukp-pill" data-do="youtube" onClick={() => run(async () => void (await h.openSongOnYoutube(props.song.id)))}>{t('book.youtube')}</button></Show>
      </div>
    </>
  );
}
