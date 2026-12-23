import { For, Repeat, Show, createEffect, createMemo, createSignal, flush, onSettled, untrack } from 'solid-js';
import type { Page, TextKey } from '../texts.ts';
import { moveByArrows } from '../ui/arrows.ts';
import { PageContext, usePage, useRun } from '../ui/context.tsx';
import { fades } from '../ui/fades.ts';
import { Icon } from '../ui/icon.tsx';
import { labels } from '../ui/room.tsx';
import { Art } from './art.tsx';
import { NO_FILTERS, decadeOptions, filtersOn, hasFilters, listOptions, ratingOptions, sourceIdsOf, sourceOptions, tagOptions, type Option } from './filters.ts';
import { columns, sortedBy, sourceOf } from './host.ts';
import type { Field, FilterChoices, LibraryQuery, RatingFilter, SongRow } from './host.ts';
import type { PlaceHost } from './place-host.ts';
import { SongPage } from './song-page.tsx';
import { TonightCard } from './tonight-card.tsx';
import { firstRow, moved, rowOfSlot, scrollToShow, slotCount } from './window.ts';

/** A song's page; `isSurprise`: nobody chose it. */
export interface OpenSong { readonly id: string; readonly isSurprise?: boolean }

export interface SongsPlaceProps {
  readonly page: Page;
  readonly host: PlaceHost;
  readonly opened: OpenSong | undefined;
  readonly open: (song: OpenSong | undefined) => void;
  /** What Escape does here first: false, and it is somebody else's. */
  readonly onBack: (step: () => boolean) => void;
}

/** The place "Songs" (docs/ui/tv-songs.html): the list with tonight's songs beside it, and one song opened. */
export function SongsPlace(props: SongsPlaceProps) {
  return (
    <PageContext value={props.page}>
      <Place {...props} />
    </PageContext>
  );
}

function Place(props: SongsPlaceProps) {
  const h = props.host;
  let root!: HTMLDivElement;
  const [entry, openEntry] = createSignal<number | undefined>(undefined);
  /** The song whose page was left: its row has the focus again. */
  let left: string | undefined;
  props.onBack(() => {
    if (!props.opened) return false;
    back();
    return true;
  });
  const back = () => {
    left = props.opened?.id;
    props.open(undefined);
  };
  const found = () => (props.opened ? h.songById(props.opened.id) : undefined);
  /** What is shown reads its song once more while it goes away: it keeps the last one. */
  const song = createMemo<SongRow | undefined>(before => found() ?? before);
  return (
    <div class="ukp-page ukp-songs" ref={el => (root = el)} onKeyDown={event => moveByArrows(event, root)}>
      <Show
        when={found()}
        fallback={
          <List
            {...props} entry={entry()} openEntry={openEntry} returnTo={() => {
              const id = left;
              left = undefined;
              return id;
            }}
          />
        }
      >
        {/* Made anew for every song, except for the button "Another one" and what is asked of the library */}
        <SongPage
          host={h} song={song()!} isSurprise={!!props.opened?.isSurprise} back={back} another={id => props.open({ id, isSurprise: true })}
          queued={() => {
            openEntry(h.party().queue.at(-1)?.id);
            back();
          }}
        />
      </Show>
    </div>
  );
}

const QUICK: { key: string; label: TextKey; query: Partial<LibraryQuery>; count?: RatingFilter | 'all' }[] = [
  { key: 'all', label: 'songs.all', query: { rating: null, sortBy: 'Title', descending: false }, count: 'all' },
  { key: 'liked', label: 'songs.best_liked', query: { rating: null, sortBy: 'Liked', descending: true } },
  { key: 'sung', label: 'songs.most_sung', query: { rating: null, sortBy: 'Plays', descending: true } },
  { key: 'favourites', label: 'library.filter_favourites', query: { rating: 'Favourites', sortBy: 'Title', descending: false }, count: 'Favourites' },
  { key: 'duets', label: 'library.filter_duets', query: { rating: 'Duets', sortBy: 'Title', descending: false }, count: 'Duets' },
];
const SCOPES = [['All', 'songs.everywhere'], ['Artist', 'column_name.Artist'], ['Title', 'library.search_in_title']] as const;

const isQuick = (query: LibraryQuery, quick: Partial<LibraryQuery>) =>
  [query.language, query.genre, query.decade, query.tag, query.sourceIds].every(one => one == null)
  && (query.rating ?? null) === quick.rating && query.sortBy === quick.sortBy && query.descending === quick.descending;

type ListProps = SongsPlaceProps & { entry: number | undefined; openEntry: (entry: number | undefined) => void; returnTo: () => string | undefined };

function List(props: ListProps) {
  const { t } = usePage();
  const run = useRun();
  const h = props.host;
  const [filters, showFilters] = createSignal(false);
  let root!: HTMLDivElement;
  let search!: HTMLInputElement;
  let list: HTMLDivElement | undefined;
  let look = () => {};
  const total = () => h.result()?.total ?? 0;
  const change = (query: Partial<LibraryQuery>) => run(async () => void (await h.changeQuery(query)));
  /** What is on and not said by the choices above the list. */
  const on = () => (!h.query().search && QUICK.some(quick => isQuick(h.query(), quick.query)) ? [] : filtersOn(h.query(), h.sources(), t));
  const quickCount = (count: RatingFilter | 'all') => (count === 'all' ? total() : h.result()?.filters.ratings.find(one => one.value === count)?.count ?? 0);

  // --- The rows: some twenty elements, however many songs there are ---
  const [top, setTop] = createSignal(0);
  const [size, setSize] = createSignal({ height: 600, row: 60 });
  const slots = () => slotCount(size().height, size().row);
  const scrolled = () => list && setTop(list.scrollTop);
  /** Pictures are asked for once the list stands still: nobody sees them while they rush by. */
  const [stands, setStands] = createSignal(true);
  let standsAt: ReturnType<typeof setTimeout> | undefined;
  const onScroll = () => {
    scrolled();
    setStands(false);
    clearTimeout(standsAt);
    standsAt = setTimeout(() => setStands(true), 120);
  };
  const focusRow = (row: number) => {
    const song = h.songAt(row);
    if (!list || !song) return;
    h.select(song.id);
    const to = scrollToShow(row, list.scrollTop, list.clientHeight, 0, size().row);
    if (to !== undefined) list.scrollTop = to;
    scrolled();
    flush();
    list.querySelector<HTMLElement>(`[data-row="${row}"]`)?.focus({ preventScroll: true });
  };
  const showList = (element: HTMLDivElement) => {
    list = element;
    look = () => setSize({ height: element.clientHeight, row: 3.1 * parseFloat(getComputedStyle(element).fontSize) });
    const sizes = new ResizeObserver(() => look());
    sizes.observe(element);
  };
  createEffect(() => JSON.stringify(h.query()), () => list?.scrollTo({ top: 0 }), { defer: true });
  onSettled(() => {
    const id = props.returnTo();
    if (!id) return;
    // Back from its page. The list has no height before it is on the page
    requestAnimationFrame(() => {
      look();
      if (untrack(() => h.selectedRow()) < 0) h.select(id);
      flush();
      const row = untrack(() => h.selectedRow());
      if (row >= 0) focusRow(row);
      else search.focus();
    });
    return () => clearTimeout(standsAt);
  });

  const addAtOnce = (song: SongRow) => run(async () => void (await h.addSong(song.id, [])));
  props.onBack(() => {
    if (props.opened) return false;
    if (filters()) {
      showFilters(false);
      flush();
      search.closest('.ukp-search-row')?.querySelector<HTMLElement>('[data-do="filter"]')?.focus();
      return true;
    }
    if (!h.query().search) return false;
    change({ search: '' });
    search.focus();
    return true;
  });
  const keys = (event: KeyboardEvent) => {
    if (event.isComposing || event.defaultPrevented) return;
    const on = event.target as HTMLElement;
    const isCtrl = event.ctrlKey || event.metaKey;
    if ((event.key === '/' && !on.matches('input')) || (isCtrl && event.key === 'f')) {
      event.preventDefault();
      search.focus();
      return search.select();
    }
    if (isCtrl || event.altKey) return;
    if (on === search && (event.key === 'Enter' || event.key === 'ArrowDown') && !filters() && h.rowCount()) {
      event.preventDefault();
      // What was typed last is searched for first
      return run(async () => {
        await h.changeQuery({});
        flush();
        focusRow(0);
      });
    }
    if (!on.dataset['row']) return;
    const row = Number(on.dataset['row']);
    const whole = Math.max(1, Math.floor(size().height / size().row));
    const by = ({ ArrowUp: -1, ArrowDown: 1, Home: -Infinity, End: Infinity, PageDown: whole, PageUp: -whole } as Record<string, number>)[event.key];
    // Up from the first one leads out of the list
    if (by !== undefined && !(event.key === 'ArrowUp' && row === 0)) {
      event.preventDefault();
      return focusRow(moved(row, by, h.rowCount()));
    }
    const song = h.songAt(row);
    if (!song) return;
    const key = event.key.toLowerCase();
    if (key === 'q' && !event.repeat) addAtOnce(song);
    else if (key === 'i') props.open({ id: song.id });
    else if (key === 'h' && !event.repeat) run(async () => void (await h.changeMark(song.id, { favourite: !h.markOf(song.id).favourite })));
    else return;
    event.preventDefault();
  };
  /** Its button goes away with it: the focus goes to the next one, else to "Filter and sort". */
  const turnOff = (off: Partial<LibraryQuery>) => run(async () => {
    await h.changeQuery(off);
    flush();
    (root.querySelector<HTMLElement>('.ukp-on button') ?? root.querySelector<HTMLElement>('[data-do="filter"]'))?.focus();
  });
  const surprise = () => {
    const id = h.anySong();
    if (id) props.open({ id, isSurprise: true });
  };

  return (
    <div class="ukp-both" ref={el => (root = el)} onKeyDown={keys}>
      <section class="ukp-book" aria-label={t('book.title')}>
        <div class="ukp-search-row" data-first>
          <label class="ukp-search">
            <Icon name="search" />
            <input
              ref={el => (search = el)} type="text" data-do="search" autocomplete="off" spellcheck={false} aria-label={t('library.search_tip')} placeholder={t('songs.search', total())}
              value={h.query().search} onInput={event => {
                showFilters(false);
                change({ search: event.currentTarget.value });
              }}
            />
            <Show when={h.query().search}>
              <button
                type="button" class="ukp-round" data-do="clear-search" aria-label={t('songs.clear_search')} onClick={() => {
                  change({ search: '' });
                  search.focus();
                }}
              >
                <Icon name="close" />
              </button>
            </Show>
          </label>
          <button type="button" class="ukp-pill" data-do="surprise" disabled={!total()} onClick={surprise}><Icon name="dice" />{t('songs.surprise')}</button>
          <button type="button" class="ukp-pill" data-do="filter" aria-pressed={filters() || hasFilters({ ...h.query(), search: '' }) ? 'true' : 'false'} onClick={() => showFilters(open => !open)}>
            <Icon name="tune" />{t('songs.filter')}
          </button>
        </div>
        <Show
          when={!filters()}
          fallback={<Filters host={h} change={change} show={() => {
            showFilters(false);
            flush();
            if (h.rowCount()) requestAnimationFrame(() => focusRow(0));
          }} />}
        >
          <div class="ukp-pills ukp-quick">
            <Show
              when={h.query().search}
              fallback={
                <For each={QUICK}>
                  {quick => (
                    <button type="button" class="ukp-pill" data-quick={quick.key} aria-pressed={isQuick(h.query(), quick.query) ? 'true' : 'false'} onClick={() => change({ ...NO_FILTERS, ...quick.query })}>
                      {t(quick.label)}<Show when={quick.count}>{count => <small>{quickCount(count())}</small>}</Show>
                    </button>
                  )}
                </For>
              }
            >
              <span class="ukp-soft">{t('songs.search_in')}</span>
              <For each={SCOPES}>
                {([scope, label]) => (
                  <button type="button" class="ukp-pill" data-scope={scope} aria-pressed={h.query().searchIn === scope ? 'true' : 'false'} onClick={() => change({ searchIn: scope })}>{t(label)}</button>
                )}
              </For>
            </Show>
          </div>
          <Show when={on().length}>
            <div class="ukp-pills ukp-on" role="group" aria-label={t('songs.filters_on')}>
              <For each={on()} keyed={one => one.key}>
                {one => (
                  <button type="button" class="ukp-pill" data-on={one().key} aria-label={t('songs.filter_off', one().label)} onClick={() => turnOff(one().off)}>
                    <span>{one().label}</span><Icon name="close" />
                  </button>
                )}
              </For>
              <button type="button" class="ukp-pill" data-do="clear-filters" onClick={() => turnOff({ ...NO_FILTERS, search: h.query().search })}>{t('songs.clear_filters')}</button>
            </div>
          </Show>
          <Show when={h.rowCount()} fallback={<Show when={h.result()}><Nothing host={h} total={total()} change={change} search={() => search.focus()} /></Show>}>
            <div class="ukp-list-box">
              <div class="ukp-list" ref={showList} onScroll={onScroll}>
                <div style={{ height: `${h.rowCount() * 3.1}em` }}>
                  <Repeat count={slots()}>
                    {slot => {
                      const row = () => rowOfSlot(slot, firstRow(top(), size().row), slots());
                      // A row that goes away reads its song once more: it keeps the last one
                      const song = createMemo<SongRow | undefined>(before => h.songAt(row()) ?? before);
                      return <Show when={h.songAt(row())}><Row host={h} song={song()!} row={row()} stands={stands()} open={() => props.open({ id: song()!.id })} /></Show>;
                    }}
                  </Repeat>
                </div>
              </div>
            </div>
          </Show>
        </Show>
      </section>
      <TonightCard host={h} opened={props.entry} open={props.openEntry} />
    </div>
  );
}

function Row(props: { host: PlaceHost; song: SongRow; row: number; stands: boolean; open: () => void }) {
  const { t, tip } = usePage();
  const h = props.host;
  const mark = () => h.markOf(props.song.id);
  const failure = () => h.failures().get(props.song.id);
  const isAway = () => sourceOf(h, props.song)?.available === false;
  const plays = () => h.numbers().plays[props.song.id] ?? 0;
  const liked = () => h.numbers().ratings[props.song.id]?.liked;
  return (
    <button
      type="button" class={['ukp-song', { away: isAway() }]} data-row={props.row} data-song={props.song.id} style={{ top: `${props.row * 3.1}em` }}
      onFocus={() => h.select(props.song.id)} onClick={() => props.open()}
    >
      <Art host={h} song={props.song} stands={props.stands} />
      <span class="ukp-names">
        <b>{props.song.title}</b>
        <span class="ukp-line">
          <small>{props.song.artist}{isAway() ? ` · ${t('songs.away')}` : ''}</small>
          <Show when={failure()}>{why => <i class="ukp-tag bad" title={tip(t('library.load_failed_tip', why().atMs, why().reason))}>{t('songs.failed')}</i>}</Show>
          <Show when={mark().broken}><i class="ukp-tag bad" title={tip(mark().note || undefined)}>{t('songs.broken')}</i></Show>
          <Show when={mark().blacklisted}><i class="ukp-tag bad">{t('songs.blacklisted')}</i></Show>
          <Show when={props.song.isDraft}><i class="ukp-tag" title={tip(t('details.draft'))}>{t('songs.draft')}</i></Show>
          <Show when={props.song.isDuet}><i class="ukp-tag">{t('songs.duet')}</i></Show>
          <Show when={mark().favourite}><Icon name="heart" class="ukp-heart" /></Show>
        </span>
      </span>
      <span class="ukp-number"><Show when={liked()}>{stars => <><i>★</i> {t('songs.stars', stars())}</>}</Show></span>
      <span class="ukp-number soft">{plays() ? t(plays() === 1 ? 'songs.sung_once' : 'songs.sung', plays()) : ''}</span>
    </button>
  );
}

function Nothing(props: { host: PlaceHost; total: number; change: (query: Partial<LibraryQuery>) => void; search: () => void }) {
  const { t } = usePage();
  const run = useRun();
  const h = props.host;
  const word = () => h.query().search.trim();
  const isEverywhere = () => h.query().searchIn === 'All';
  const folder = (isFirst: boolean) => (
    <button type="button" class={['ukp-pill', { on: isFirst }]} data-do="folder" onClick={() => run(async () => void (await h.addFolder()))}>{t('songs.add_folder')}</button>
  );
  return (
    <div class="ukp-nothing">
      <Show
        when={props.total}
        fallback={<><h2>{h.scanning() ? t('sources.scanning', h.scanning()!.songs, h.scanning()!.files) : t('songs.none_yet')}</h2><p>{t('songs.none_yet_about')}</p><div class="ukp-pills">{folder(true)}</div></>}
      >
        <h2>{word() ? t('songs.no_match', word()) : t('app.no_match')}</h2>
        <p>{t(!word() ? 'songs.no_match_filters' : isEverywhere() ? 'songs.searched_all' : 'songs.searched_some', props.total)}</p>
        <div class="ukp-pills">
          <Show when={word() && !isEverywhere()}>
            <button type="button" class="ukp-pill on" data-do="everywhere" onClick={() => props.change({ searchIn: 'All' })}>{t('songs.search_everywhere')}</button>
          </Show>
          <Show when={word()}>
            <button type="button" class={['ukp-pill', { on: isEverywhere() }]} data-do="make" onClick={() => run(async () => void (await h.make(word())))}>+ {t('songs.make')}</button>
          </Show>
          <button type="button" class="ukp-pill" data-do="clear-all" onClick={() => {
            props.change({ ...NO_FILTERS, searchIn: 'All' });
            props.search();
          }}>{t(word() ? 'songs.clear_search' : 'songs.clear_all')}</button>
          {folder(false)}
        </div>
      </Show>
    </div>
  );
}

const SORTS: readonly { field: Field; label: TextKey }[] = [
  { field: 'Liked', label: 'songs.best_liked' }, { field: 'Plays', label: 'songs.most_sung' }, { field: 'Title', label: 'library.search_in_title' },
  { field: 'Artist', label: 'column_name.Artist' }, { field: 'Year', label: 'column_name.Year' },
];
const FEW = 5;

export interface FiltersProps {
  readonly host: Pick<PlaceHost, 'query' | 'result' | 'sources' | 'rowCount'>;
  readonly change: (query: Partial<LibraryQuery>) => void;
  /** The button that shows what is left. */
  readonly show: () => void;
}

/** Filter and sort: on the page "Songs", and over the Workshop's table. */
export function Filters(props: FiltersProps) {
  const { t } = usePage();
  const h = props.host;
  const query = () => h.query();
  const filters = () => h.result()?.filters as FilterChoices;
  const sorts = () => [...SORTS, ...columns.filter(field => field !== 'Media' && !SORTS.some(one => one.field === field)).map(field => ({ field, label: (field === 'Title' ? 'library.search_in_title' : labels[field]) as TextKey }))];
  const ratings = () => ratingOptions(filters(), t).slice(1);
  const drafts = () => tagOptions(filters(), t).slice(1).find(one => one.value.toLowerCase() === 'draft');
  const only = (): Option[] => {
    const marks = ratings().filter(one => !one.value.startsWith('Stars'));
    const draft = drafts();
    return draft ? [...marks.slice(0, 2), draft, ...marks.slice(2)] : marks;
  };
  const isDraft = (value: string) => value.toLowerCase() === 'draft';
  const source = () => ((query().sourceIds?.length ?? 0) > 1 ? 'local' : query().sourceIds?.[0]);
  const rating = (value: string) => props.change({ rating: query().rating === value ? null : (value as RatingFilter) });
  const pick = (key: 'language' | 'genre' | 'tag') => (value: string) => props.change({ [key]: query()[key] === value ? null : value });
  return (
    <Show when={h.result()}>
      <div class="ukp-card ukp-filters">
        <div class="ukp-filter-rows" ref={fades}>
          <span class="ukp-label">{t('songs.sort_by')}</span>
          <Choices
            options={sorts().map(one => ({ value: one.field, label: `${t(one.label)}${query().sortBy === one.field ? (query().descending ? ' ↓' : ' ↑') : ''}` }))}
            isOn={value => query().sortBy === value} choose={value => props.change(sortedBy(query(), value as Field))}
          />
          <span class="ukp-label">{t('songs.only')}</span>
          <Choices options={only()} isOn={value => (isDraft(value) ? isDraft(query().tag ?? '') : query().rating === value)} choose={value => (isDraft(value) ? pick('tag')(value) : rating(value))} />
          <Show when={filters().languages.length}>
            <span class="ukp-label">{t('column_name.Language')}</span>
            <Choices options={listOptions('', 0, filters().languages).slice(1)} isOn={value => query().language === value} choose={pick('language')} />
          </Show>
          <Show when={filters().genres.length}>
            <span class="ukp-label">{t('column_name.Genre')}</span>
            <Choices options={listOptions('', 0, filters().genres).slice(1)} isOn={value => query().genre === value} choose={pick('genre')} />
          </Show>
          <Show when={filters().decades.length}>
            <span class="ukp-label">{t('songs.years')}</span>
            <Choices options={decadeOptions(filters(), t)} few={12} isOn={value => query().decade === Number(value)} choose={value => props.change({ decade: query().decade === Number(value) ? null : Number(value) })} />
          </Show>
          <Show when={filters().tags.some(one => !isDraft(one.value))}>
            <span class="ukp-label">{t('column_name.Tags')}</span>
            <Choices options={tagOptions(filters(), t).slice(1).filter(one => !isDraft(one.value))} isOn={value => query().tag === value} choose={pick('tag')} />
          </Show>
          <span class="ukp-label">{t('songs.on_usdb')}</span>
          <Choices options={ratings().filter(one => one.value.startsWith('Stars'))} isOn={value => query().rating === value} choose={rating} />
          <span class="ukp-label">{t('songs.from')}</span>
          <Choices options={sourceOptions(filters(), h.sources(), t).slice(1)} isOn={value => source() === value} choose={value => props.change({ sourceIds: source() === value ? null : sourceIdsOf(value, h.sources()) })} />
        </div>
        <div class="ukp-pills">
          <button type="button" class="ukp-pill on" data-do="show" onClick={() => props.show()}>{t('songs.show', h.rowCount())}</button>
          <button type="button" class="ukp-pill" data-do="clear-all" onClick={() => props.change({ ...NO_FILTERS, sortBy: 'Title', descending: false })}>{t('songs.clear_all')}</button>
        </div>
      </div>
    </Show>
  );
}

/** Some as buttons; "10 more…" shows all of them in the same place. What is chosen is always there. */
function Choices(props: { options: readonly Option[]; few?: number; isOn: (value: string) => boolean; choose: (value: string) => void }) {
  const { t } = usePage();
  const [all, setAll] = createSignal(false);
  let row!: HTMLDivElement;
  const few = () => props.few ?? FEW;
  const shown = () => (all() || props.options.length <= few() + 1 ? props.options : props.options.filter((one, i) => i < few() || props.isOn(one.value)));
  return (
    <div class="ukp-pills" ref={el => (row = el)}>
      <For each={shown()} keyed={one => one.value}>
        {one => (
          <button type="button" class="ukp-pill" data-value={one().value} style={{ opacity: props.isOn(one().value) ? 1 : one().opacity ?? 1 }} aria-pressed={props.isOn(one().value) ? 'true' : 'false'} onClick={() => props.choose(one().value)}>
            {one().label}<Show when={one().count !== undefined}><small>{one().count}</small></Show>
          </button>
        )}
      </For>
      <Show when={shown().length < props.options.length}>
        <button
          type="button" class="ukp-pill" data-do="more" onClick={() => {
            const at = shown().length;
            setAll(true);
            flush();
            row.querySelectorAll('button')[at]?.focus();
          }}
        >
          {t('songs.more', props.options.length - shown().length)}
        </button>
      </Show>
    </div>
  );
}
