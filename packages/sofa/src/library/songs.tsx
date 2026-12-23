import type { JSX } from '@solidjs/web';
import { For, Repeat, Show, createEffect, createMemo, createSignal, onSettled } from 'solid-js';
import type { Page, TextKey } from '../texts.ts';
import { labels } from '../ui/room.tsx';
import { columns, cell, sortedBy, sourceOf } from './host.ts';
import type { SongsHost, SongRow, Field, LibraryQuery, RatingFilter } from './host.ts';
import { NO_FILTERS, hasFilters, ratingOptions, tagOptions, sourceOptions, sourceIdsOf, listOptions, type Option } from './filters.ts';
import { ROW_HEIGHT, firstRow, moved, rowOfSlot, scrollToShow, slotCount } from './window.ts';
import { Tonight, Who } from './tonight.tsx';
import { Details } from './details.tsx';

/**
 * The same table in the Workshop: a first column with what the engine does with each song, the Workshop's bar above
 * the filters, several songs chosen at once, its menu, and a double click or Enter that opens the song to work on.
 * No queue beside it.
 */
export interface WorkshopTable {
  bar: () => JSX.Element;
  status: { label: string; cell: (song: SongRow) => JSX.Element };
  open: (song: SongRow) => void;
  isSelected: (id: string) => boolean;
  selectMore: (id: string, range: boolean) => void;
  menu: (song: SongRow, x: number, y: number) => void;
  footer?: () => JSX.Element;
}
export interface Props { page: Page; host: SongsHost; workshop?: WorkshopTable }
type Modal = { details: SongRow } | { add: SongRow } | { entry: number };
export interface Desk extends Props { open: (modal?: Modal) => void; run: (action: () => unknown) => void }
const names = { ...labels, Title: 'library.search_in_title' } as const;
const hints = { All: 'library.search_title_artist', Artist: 'library.search_artist', Title: 'library.search_title' } as const;
const tips: Partial<Record<Field, TextKey>> = {
  Rating: 'library.popularity_usdb_100_499', Plays: 'book.plays_tip', Ratings: 'library.ratings_tip',
  Liked: 'library.liked_tip', Accuracy: 'library.accuracy_tip',
};

export function Songs(p: Props) {
  const { host: h, page: { t, failed } } = p;
  const [modal, open] = createSignal<Modal>();
  const run = async (action: () => unknown) => { try { await action(); } catch (e) { failed(e); } };
  const desk = { ...p, open, run };
  createEffect(modal, value => { if (!value) table.focus(); }, { defer: true });
  const [top, scroll] = createSignal(0);
  const [height, resize] = createSignal(600);
  const slots = () => slotCount(height());
  const shown = createMemo(() => columns.filter(c => c === 'Title' || h.columns().includes(c)));
  const tracks = () => (p.workshop ? 'minmax(10em,1.6fr) ' : '') + shown().map(c => c === 'Title' ? 'minmax(13em,3fr)' : c === 'Artist' ? 'minmax(10em,2fr)'
    : ['Year','Bpm'].includes(c) ? '5.2em' : c === 'Media' ? '5.5em' : c === 'Ratings' ? '6em' : '8em').join(' ');
  const selected = createMemo(() => h.selectedRow());
  const current = () => h.songAt(selected());
  let table!: HTMLDivElement, search!: HTMLInputElement;
  onSettled(() => {
    const observer = new ResizeObserver(() => resize(table.clientHeight));
    observer.observe(table);
    // Whoever just chose the place in the row stays there
    if (document.activeElement === document.body) table.focus({ preventScroll: true });
    return () => observer.disconnect();
  });
  createEffect(() => JSON.stringify(h.query()), () => table.scrollTo({ top: 0 }), { defer: true });
  createEffect(selected, row => {
    if (row < 0) return;
    const to = scrollToShow(row, table.scrollTop, table.clientHeight, 40);
    if (to !== undefined) table.scrollTo({ top: to });
  });
  const choose = (row: number) => { h.select(h.songAt(row)?.id); table.focus(); };
  const keys = (e: KeyboardEvent) => {
    if (e.isComposing || e.defaultPrevented) return;
    const el = e.target as HTMLElement;
    const dialog = el.closest('dialog');
    if (!dialog && (e.key === '/' || ((e.ctrlKey || e.metaKey) && e.key === 'f')) && el !== search) {
      e.preventDefault(); search.focus(); search.select(); return;
    }
    if (el === search && ['Enter','ArrowDown'].includes(e.key)) {
      e.preventDefault(); void run(async () => { await h.changeQuery({}); choose(0); }); return;
    }
    if (el === search && e.key === 'Escape') {
      e.preventDefault(); e.stopPropagation();
      if (search.value) void run(() => h.changeQuery({search:''}));
      else table.focus();
      return;
    }
    if (el.matches('input,textarea') || (el.matches('select') && !['ArrowLeft','ArrowRight'].includes(e.key))) return;
    if (e.key.startsWith('Arrow') || el === table) e.stopPropagation();
    if (el === table) {
      const by: Record<string, number> = { ArrowUp: -1, ArrowDown: 1, Home: -Infinity, End: Infinity,
        PageDown: Math.floor((height()-40)/ROW_HEIGHT), PageUp: -Math.floor((height()-40)/ROW_HEIGHT) };
      if (by[e.key] !== undefined) { e.preventDefault(); choose(moved(selected(), by[e.key]!, h.rowCount())); return; }
      const song = current() ?? h.songAt(0);
      if (song && e.key.toLowerCase() === 'h' && !e.repeat) {
        e.preventDefault();
        void run(() => h.changeMark(song.id,{favourite:!h.markOf(song.id).favourite}));
        return;
      }
      if (song && ['enter','i','q'].includes(e.key.toLowerCase())) {
        e.preventDefault(); h.select(song.id);
        if (e.key.toLowerCase() === 'i') open({ details: song });
        else if (e.key === 'Enter' && p.workshop) p.workshop.open(song);
        else if (sourceOf(h,song)?.available !== false) open({ add: song });
        return;
      }
    }
    if (!e.key.startsWith('Arrow')) return;
    const all = [...(dialog ?? el.closest('.uks-songs')!).querySelectorAll<HTMLElement>('button:enabled,input,select,[role=grid]')];
    const step = ['ArrowUp','ArrowLeft'].includes(e.key) ? -1 : 1;
    e.preventDefault();
    all[(all.indexOf(el)+step+all.length)%all.length]?.focus();
  };
  return <main class={{ 'uks-songs': true, workshop: !!p.workshop }} onKeyDown={keys}>
    <section class="book">
      <header><h1>{t('book.title')}</h1><span>{t('library.songs',h.rowCount(),h.result()?.total ?? 0)}</span>
        <Show when={h.scanning()}>{v => <span>{t('sources.scanning',v().songs,v().files)}</span>}</Show>
        <input ref={el => search = el} type="search" placeholder={t(hints[h.query().searchIn])} aria-label={t('library.search_tip')}
          value={h.query().search} onInput={e => void run(() => h.changeQuery({ search: e.currentTarget.value }))} />
        <For each={['All','Title','Artist'] as const}>{scope =>
          <button aria-pressed={(h.query().searchIn === scope) ? 'true' : 'false'} onClick={() => run(() => h.changeQuery({ searchIn: scope }))}>
            {t(scope === 'All' ? 'library.search_in_all' : names[scope])}</button>}</For>
      </header>
      <Show when={p.workshop}>{w => w().bar()}</Show>
      <Filters {...desk} />
      <div class="catalog" role="grid" tabindex={0} aria-label={t('book.title')} aria-rowcount={h.rowCount()}
        ref={el => table = el} onScroll={e => scroll(e.currentTarget.scrollTop)}>
        <div style={{ '--tracks': tracks() }}>
          <div class="book-head" role="row"><Show when={p.workshop}>{w => <button disabled>{w().status.label}</button>}</Show><For each={shown()}>{c =>
            <button disabled={c === 'Media'} title={tips[c] && p.page.tip(t(tips[c]!))}
              onClick={() => run(() => h.changeQuery(sortedBy(h.query(),c)))}>
              {t(names[c])}{h.query().sortBy === c ? h.query().descending ? ' ↓' : ' ↑' : ''}</button>
          }</For></div>
          <div class="records" style={{ height: h.rowCount()*ROW_HEIGHT+'px' }}>
            <Repeat count={slots()}>{slot => {
              const row = () => rowOfSlot(slot, firstRow(top()), slots());
              const song = createMemo(() => h.songAt(row()));
              return <Show when={song()}>{s =>
                <div role="row" aria-rowindex={row()+1}
                  aria-selected={(p.workshop ? p.workshop.isSelected(s().id) : row() === selected()) ? 'true' : 'false'}
                  class={{ 'song-row': true, selected: !!p.workshop?.isSelected(s().id), offline: sourceOf(h,s())?.available === false }}
                  title={sourceOf(h,s())?.available === false ? t('library.source_not_connected',sourceOf(h,s())!.label) : undefined}
                  style={{ top: row()*ROW_HEIGHT+'px', height: ROW_HEIGHT+'px' }}
                  onClick={e => {
                    if (p.workshop && (e.ctrlKey || e.metaKey || e.shiftKey)) { p.workshop.selectMore(s().id, e.shiftKey); return; }
                    choose(row());
                  }}
                  onDblClick={() => p.workshop ? p.workshop.open(s()) : open({ details: s() })}
                  onContextMenu={e => {
                    e.preventDefault();
                    if (p.workshop) { if (!p.workshop.isSelected(s().id)) choose(row()); p.workshop.menu(s(), e.clientX, e.clientY); }
                    else { choose(row()); open({ details: s() }); }
                  }}>
                  <Show when={p.workshop}>{w => <span role="gridcell" class="status">{w().status.cell(s())}</span>}</Show>
                  <For each={shown()}>{c => {
                    const value = () => cell(h,s(),c);
                    const hint = () => c === 'Media' ? [s().hasAudio && t('library.local_audio'),s().hasVideo && t('library.local_video'),s().hasYoutube && t('book.youtube')].filter(Boolean).join(' · ') : String(value() ?? '');
                    return <span role="gridcell" title={p.page.tip(hint())}>
                      <Show when={c === 'Title'}><Badges {...p} song={s()} /></Show>{value()}
                    </span>;
                  }}</For>
                </div>}
              </Show>;
            }}</Repeat>
          </div>
        </div>
        <Show when={!h.rowCount()}><p>{t(h.result()?.total ? 'app.no_match' : 'library.no_songs_yet_add')}
          <button onClick={() => run(h.addFolder)}>{t('sources.add_folder')}</button></p></Show>
      </div>
      <footer>
        <Show when={p.workshop?.footer}>{f => f()()}</Show>
        <Show when={!p.workshop && h.music}>{line => line()()}</Show>
        <Show when={h.session}>{s => <button onClick={() => run(s().open)}>{s().label}</button>}</Show>
        <Show when={h.shortcuts}><button onClick={() => run(h.shortcuts!)}>{t('shortcuts.button')}</button></Show>
        <Actions {...desk} song={current()} />
      </footer>
    </section>
    <Show when={!p.workshop}><Tonight {...desk} /></Show>
    <Show when={modal()} keyed>{m =>
      <dialog ref={el => { queueMicrotask(() => { if (el.isConnected) el.showModal(); }); }} onCancel={() => open()}>
        <button class="close" onClick={() => open()}>{t('settings.close')}</button>
        {'details' in m ? <Details {...desk} song={m.details}/> : <Who {...desk} choice={m}/>}
      </dialog>}
    </Show>
  </main>;
}

export function Actions(p: Desk & { song: SongRow | undefined; details?: boolean }) {
  const { page: { t }, host: h } = p;
  return <>
    <Show when={!p.details}><button disabled={!p.song} onClick={() => p.open({ details: p.song! })}>{t('library.details')}</button></Show>
    <button disabled={!p.song?.chart} onClick={() => { p.open(); p.run(() => h.edit(p.song!)); }}>{t('book.edit')}</button>
    <button class="go" disabled={!p.song || sourceOf(h,p.song)?.available === false} onClick={() => p.open({ add: p.song! })}>{t('library.add_queue')}</button>
  </>;
}

function Badges(p: Props & { song: SongRow }) {
  const mark = () => p.host.markOf(p.song.id);
  const { t, tip } = p.page;
  return <b>
    <Show when={p.host.failures().get(p.song.id)}>{f => <i title={tip(t('library.load_failed_tip',f().atMs,f().reason))}>⚠</i>}</Show>
    <Show when={mark().broken}><i title={tip(mark().note || t('details.broken'))}>⚒</i></Show>
    <Show when={mark().blacklisted}><i title={tip(t('details.blacklist'))}>⊘</i></Show>
    <Show when={mark().favourite}><i title={tip(t('details.favourite'))}>♥</i></Show>
    <Show when={p.song.isDuet}><i title={tip(t('details.duet'))}>♫</i></Show>
    <Show when={p.song.isDraft}><i title={tip(t('details.draft'))}>✎</i></Show>
  </b>;
}

function Filters(p: Desk) {
  const { host:h, page:{t} } = p;
  const change = (q: Partial<LibraryQuery>) => p.run(() => h.changeQuery(q));
  const select = (options: Option[], value: string | null | undefined, set: (v:string) => void) =>
    <select aria-label={options[0]!.label} value={value ?? ''} onChange={e => set(e.currentTarget.value)}>
      <For each={options} keyed={o => o.value}>{o => <option value={o().value}>{o().label} ({o().count})</option>}</For>
    </select>;
  return <div class="filters"><Show when={h.result()?.filters}>{f => <>
    {select(ratingOptions(f(),t),h.query().rating,v => change({rating:(v || null) as RatingFilter | null}))}
    {select(listOptions(t('library.filter_language'),f().languageTotal,f().languages),h.query().language,v => change({language:v || null}))}
    {select(listOptions(t('library.filter_genre'),f().genreTotal,f().genres),h.query().genre,v => change({genre:v || null}))}
    {select(tagOptions(f(),t),h.query().tag,v => change({tag:v || null}))}
    {select(sourceOptions(f(),h.sources(),t), (h.query().sourceIds?.length ?? 0)>1 ? 'local' : h.query().sourceIds?.[0],
      v => change({sourceIds:sourceIdsOf(v,h.sources())}))}
    <button disabled={!hasFilters(h.query())} onClick={() => change(NO_FILTERS)}>{t('book.reset')}</button>
  </>}</Show></div>;
}
