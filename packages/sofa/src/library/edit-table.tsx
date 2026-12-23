/** All songs of the library as a table, to work on them (docs/ui/tv-workshop-list.html, "All songs, to edit"). */
import type { JSX } from '@solidjs/web';
import { For, Repeat, Show, createEffect, createMemo, createSignal, onSettled } from 'solid-js';
import type { Page, TextKey } from '../texts.ts';
import { moveByArrows } from '../ui/arrows.ts';
import { PageContext } from '../ui/context.tsx';
import { Icon } from '../ui/icon.tsx';
import type { IconName } from '../ui/icon.tsx';
import { labels } from '../ui/room.tsx';
import { cell, columns, sortedBy, sourceOf } from './host.ts';
import type { Field, LibraryQuery, SongRow, SongsHost } from './host.ts';
import { hasFilters } from './filters.ts';
import { Filters } from './songs-page.tsx';
import { firstRow, moved, rowOfSlot, scrollToShow, slotCount } from './window.ts';

export type EditTableHost = Pick<SongsHost, 'columns' | 'query' | 'changeQuery' | 'sources' | 'result' | 'scanning' | 'rowCount' | 'songAt' | 'selectedRow' | 'select' | 'numbers'>;

export interface EditTableProps {
  readonly page: Page;
  readonly host: EditTableHost;
  readonly light?: boolean;
  /** Its name, and the way back to the page it belongs to. */
  readonly title: string;
  readonly back: { readonly label: string; readonly run: () => void };
  /** What is shown: all, the drafts, … */
  readonly kinds: readonly { readonly id: string; readonly label: string; readonly count: string | undefined; readonly isOn: boolean; readonly run: () => void }[];
  /** The first column: how far a song is. */
  readonly status: { readonly label: string; readonly cell: (song: SongRow) => JSX.Element };
  readonly open: (song: SongRow) => void;
  readonly isChosen: (id: string) => boolean;
  /** One more, or one less; `range`: all up to it. */
  readonly choose: (id: string, range: boolean) => void;
  readonly menu: (song: SongRow, x: number, y: number) => void;
  /** Under the table: how many are chosen, and what can be done with them. */
  readonly chosen: string;
  readonly actions: readonly { readonly id: string; readonly label: string; readonly icon?: IconName; readonly primary?: boolean; readonly disabled?: boolean; readonly run: () => void }[];
  readonly foot?: JSX.Element;
}

const WIDTHS: Partial<Record<Field, string>> = {
  Title: 'minmax(12em, 3.2fr)', Artist: 'minmax(8em, 2fr)', Plays: '7.5em', Liked: '7.5em', Accuracy: '7.5em', Ratings: '7.5em', Year: '4em', Bpm: '4em', Media: '4.6em',
};
const nameOf = (field: Field): TextKey => (field === 'Title' ? 'library.search_in_title' : labels[field]);
const TIPS: Partial<Record<Field, TextKey>> = {
  Rating: 'library.popularity_usdb_100_499', Plays: 'book.plays_tip', Ratings: 'library.ratings_tip', Liked: 'library.liked_tip', Accuracy: 'library.accuracy_tip',
};
/** In em of the table. */
const ROW_EM = 2.6;

export function EditTable(props: EditTableProps) {
  return (
    <PageContext value={props.page}>
      <Table {...props} />
    </PageContext>
  );
}

function Table(props: EditTableProps) {
  const h = props.host;
  const { t, tip, failed } = props.page;
  let root!: HTMLDivElement;
  let grid!: HTMLDivElement;
  let search!: HTMLInputElement;
  const [filters, showFilters] = createSignal(false);
  const [top, setTop] = createSignal(0);
  const [size, setSize] = createSignal({ height: 600, row: 40 });
  const slots = () => slotCount(size().height, size().row);
  const fields = createMemo(() => columns.filter(field => field === 'Title' || h.columns().includes(field)));
  const tracks = () => `2.2em minmax(13em, 1.5fr) ${fields().map(field => WIDTHS[field] ?? 'minmax(5.6em, 1fr)').join(' ')}`;
  const change = (query: Partial<LibraryQuery>) => void h.changeQuery(query).catch(failed);

  onSettled(() => {
    const look = () => grid.clientHeight && setSize({ height: grid.clientHeight, row: Math.round(parseFloat(getComputedStyle(grid).fontSize) * ROW_EM) });
    const sizes = new ResizeObserver(look);
    sizes.observe(grid);
    return () => sizes.disconnect();
  });
  createEffect(() => JSON.stringify(h.query()), () => grid.scrollTo({ top: 0 }), { defer: true });
  const selected = createMemo(() => h.selectedRow());
  createEffect(
    () => [selected(), size()] as const,
    ([row, { height, row: rowHeight }]) => {
      const to = row < 0 ? undefined : scrollToShow(row, grid.scrollTop, height, rowHeight, rowHeight);
      if (to !== undefined) grid.scrollTo({ top: to });
    },
  );

  const keys = (event: KeyboardEvent) => {
    if (event.target === search && event.key === 'ArrowDown' && h.rowCount() && !filters()) {
      event.preventDefault();
      if (selected() < 0) h.select(h.songAt(0)?.id);
      return grid.focus();
    }
    if (event.target === search && event.key === 'Escape' && search.value) {
      event.preventDefault();
      event.stopPropagation();
      return change({ search: '' });
    }
    if (event.target === grid && !event.ctrlKey && !event.metaKey && !event.altKey) {
      const page = Math.max(1, Math.floor(size().height / size().row) - 2);
      const by = { ArrowUp: -1, ArrowDown: 1, Home: -Infinity, End: Infinity, PageUp: -page, PageDown: page }[event.key];
      const row = selected();
      // Past the ends the arrows go on to the buttons above and below
      const leaves = (event.key === 'ArrowUp' && row <= 0) || (event.key === 'ArrowDown' && row >= h.rowCount() - 1);
      if (by !== undefined && !leaves) {
        event.preventDefault();
        return h.select(h.songAt(moved(row, by, h.rowCount()))?.id);
      }
      // Sideways through the columns that do not fit, then on to the buttons
      const side = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
      const at = grid.scrollLeft;
      if (side && (side < 0 ? at > 0 : at < grid.scrollWidth - grid.clientWidth - 1)) {
        event.preventDefault();
        return grid.scrollBy({ left: side * size().row * 4 });
      }
      const song = h.songAt(row);
      if (song && event.key === 'Enter') {
        event.preventDefault();
        return props.open(song);
      }
    }
    moveByArrows(event, root);
  };

  return (
    <div class={['ukp-page ukp-edit', { 'ukp-light': !!props.light }]} aria-label={props.title} ref={el => (root = el)} onKeyDown={keys}>
      <div class="ukp-search-row">
        <button type="button" class="ukp-pill" data-do="workshop" onClick={() => props.back.run()}><Icon name="back" />{props.back.label}</button>
        <label class="ukp-search">
          <Icon name="search" />
          <input
            type="search" ref={el => (search = el)} placeholder={t('library.search_title_artist')} aria-label={t('library.search_title_artist')} value={h.query().search}
            onInput={event => change({ search: event.currentTarget.value })}
          />
        </label>
        <button type="button" class="ukp-pill" data-do="filter" aria-pressed={filters() || hasFilters({ ...h.query(), search: '' }) ? 'true' : 'false'} onClick={() => showFilters(open => !open)}>
          <Icon name="tune" />{t('songs.filter')}
        </button>
      </div>
      <div class="ukp-pills ukp-kinds">
        <For each={props.kinds} keyed={kind => kind.id}>
          {kind => (
            <button type="button" class="ukp-pill" data-shown={kind().id} aria-pressed={kind().isOn ? 'true' : 'false'} onClick={() => kind().run()}>
              {kind().label}<Show when={kind().count}>{count => <small>{count()}</small>}</Show>
            </button>
          )}
        </For>
        <Show when={h.scanning()}>{now => <span class="ukp-note">{t('sources.scanning', now().songs, now().files)}</span>}</Show>
      </div>
      <Show when={filters()}><div class="ukp-songs ukp-filter-place"><Filters host={h} change={change} show={() => showFilters(false)} /></div></Show>
      {/* Hidden, not gone: it keeps its place */}
      <div class="ukp-card ukp-table" style={{ display: filters() ? 'none' : '' }}>
        <div class="ukp-grid" role="grid" tabindex={0} aria-label={props.title} aria-rowcount={h.rowCount()} aria-multiselectable="true" ref={el => (grid = el)} onScroll={event => setTop(event.currentTarget.scrollTop)}>
          <div style={{ '--tracks': tracks() }}>
            <div class="ukp-table-head" role="row">
              <span role="columnheader" />
              <span role="columnheader">{props.status.label}</span>
              <For each={fields()}>
                {field => (
                  <button
                    type="button" role="columnheader" tabindex={-1} disabled={field === 'Media'} title={TIPS[field] && tip(t(TIPS[field]!))}
                    aria-sort={h.query().sortBy === field ? (h.query().descending ? 'descending' : 'ascending') : undefined} onClick={() => change(sortedBy(h.query(), field))}
                  >
                    {t(nameOf(field))}{h.query().sortBy === field ? (h.query().descending ? ' ↓' : ' ↑') : ''}
                  </button>
                )}
              </For>
            </div>
            <div class="ukp-rows" style={{ height: `${h.rowCount() * size().row}px` }}>
              <Repeat count={slots()}>
                {slot => {
                  const row = () => rowOfSlot(slot, firstRow(top(), size().row), slots());
                  const song = createMemo(() => h.songAt(row()));
                  return (
                    <Show when={song()}>
                      {one => (
                        <div
                          role="row" class={['song-row', { selected: props.isChosen(one().id), offline: sourceOf(h, one())?.available === false }]} aria-rowindex={row() + 1}
                          aria-selected={props.isChosen(one().id) ? 'true' : 'false'} style={{ top: `${row() * size().row}px`, height: `${size().row}px` }}
                          title={sourceOf(h, one())?.available === false ? t('library.source_not_connected', sourceOf(h, one())!.label) : undefined}
                          onClick={event => {
                            const more = event.ctrlKey || event.metaKey || event.shiftKey || !!(event.target as Element).closest('.ukp-check');
                            if (more) props.choose(one().id, event.shiftKey);
                            else h.select(one().id);
                            grid.focus({ preventScroll: true });
                          }}
                          onDblClick={event => !(event.target as Element).closest('.ukp-check') && props.open(one())}
                          onContextMenu={event => {
                            event.preventDefault();
                            if (!props.isChosen(one().id)) h.select(one().id);
                            props.menu(one(), event.clientX, event.clientY);
                          }}
                        >
                          <span class="ukp-check" role="gridcell"><i><Icon name="check" /></i></span>
                          <span role="gridcell">{props.status.cell(one())}</span>
                          <For each={fields()}>{field => <span role="gridcell" data-field={field}>{cell(h as SongsHost, one(), field)}</span>}</For>
                        </div>
                      )}
                    </Show>
                  );
                }}
              </Repeat>
            </div>
            <Show when={h.result() && !h.rowCount()}><p class="ukp-none">{t('app.no_match')}</p></Show>
          </div>
        </div>
      </div>
      <div class="ukp-pills ukp-actions">
        <b>{props.chosen}</b>
        <For each={props.actions} keyed={action => action.id}>
          {action => (
            <button type="button" class={['ukp-pill', { on: !!action().primary }]} data-do={action().id} disabled={!!action().disabled} onClick={() => action().run()}>
              <Show when={action().icon}>{icon => <Icon name={icon()} />}</Show>{action().label}
            </button>
          )}
        </For>
        <span class="ukp-end">{props.foot}</span>
      </div>
    </div>
  );
}
