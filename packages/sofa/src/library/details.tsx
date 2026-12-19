import { For, Show, createSignal, onSettled } from 'solid-js';
import { Actions, type Desk } from './songs.tsx';
import { cell, sourceOf, type SongDetails, type SongRow } from './host.ts';
import type { TextKey } from '../texts.ts';

const files = {
  Audio:'details.field_audio', Vocals:'book.vocals', Instrumental:'book.instrumental', Video:'details.field_video',
  Cover:'details.field_cover', Background:'details.field_background', Chart:'details.txt_file',
} as const;
export function Details(p: Desk & { song: SongRow }) {
  const { host:h, page:{t}, run, song } = p;
  const [more,set] = createSignal<SongDetails | null>();
  onSettled(() => { void run(async () => set(await h.songDetails(song.id))); });
  const mark = () => h.markOf(song.id);
  const failure = () => h.failures().get(song.id);
  const row = () => more()?.song ?? song;
  const rating = () => h.numbers().ratings[song.id];
  const field = (key: TextKey, value?: string | number | null) =>
    value != null && value !== '' && <><dt>{t(key)}</dt><dd>{value}</dd></>;
  return <>
    <Show when={more()?.hasPicture}><img alt="" src={h.pictureOf(song.id)}/></Show>
    <h2>{row().title}</h2><p>{row().artist} · {cell(h,song,'Source')} {row().isDraft && t('details.draft')}</p>
    <div class="book-players">
      <For each={['favourite','broken','blacklisted'] as const}>{key =>
        <button aria-pressed={(mark()[key]) ? 'true' : 'false'} onClick={() => run(() => h.changeMark(song.id,{[key]:!mark()[key]}))}>
          {t(key === 'favourite' ? 'details.favourite' : key === 'broken' ? 'details.broken' : 'details.blacklist')}
        </button>}
      </For>
      <input placeholder={t('details.what_wrong_e_g')} value={mark().note} onChange={e => {
        const note = e.currentTarget.value;
        run(() => h.changeMark(song.id,{ note }));
      }}/>
    </div>
    <div class="facts"><section><h3>{t('details.song')}</h3><dl>
      {field('details.field_voices',more()?.voice1 && more()?.voice2 ? t('details.duet_names',more()!.voice1!,more()!.voice2!) : t(row().isDuet ? 'details.duet' : 'details.solo'))}
      {field('column_name.Language',row().language)}
      {field('column_name.Genre',row().genre)}
      {field('column_name.Year',row().year)}
      {field('column_name.Edition',row().edition)}
      {field('column_name.Creator',row().creator)}
      {field('column_name.Tags',row().tags)}
      {field('column_name.Bpm',row().bpm)}
      {field('column_name.Plays',cell(h,song,'Plays'))}
      {field('column_name.Rating',cell(h,song,'Rating'))}
      {field('column_name.Ratings',rating()?.count)}
      {field('column_name.Liked',rating()?.liked && t('details.stars_of_5',rating()!.liked!))}
      {field('column_name.Accuracy',rating()?.accuracy && t('details.stars_of_5',rating()!.accuracy!))}
      {field('details.field_comment',more()?.comment)}
      {field('details.field_usdb_id',more()?.usdbId)}
      {field('details.field_usdb_views',more()?.usdbViews)}
      {field('book.youtube',more()?.youtubeId)}
    </dl></section>
    <section>
      <Show when={more() === undefined}>{t('details.loading')}</Show>
      <Show when={more()?.notes}>{n => <>
        <h3>{t('details.notes')}</h3><dl>
          {field('details.field_singing_ends',Math.floor(n().singingEndsSec/60)+':'+String(Math.floor(n().singingEndsSec%60)).padStart(2,'0'))}
          {field('details.field_phrases_notes',n().phrases+' / '+n().notes)}
          {field('details.field_golden',Math.round(n().goldenShare*100)+' %')}
          {field('details.field_rap',n().rapNotes)}
          {field('details.field_freestyle',n().freestyleNotes)}
          {field('details.field_pitch_range',n().lowest && n().highest ? n().lowest+' – '+n().highest : null)}
        </dl></>}
      </Show>
      <Show when={more()?.files.length}><h3>{t('details.files')}</h3>
        <dl><For each={more()?.files}>{f => field(files[f.kind],(f.exists ? '✓ ' : '✗ ')+f.name)}</For></dl>
      </Show>
      <h3>{t('details.problems')}</h3>
      <Show when={failure()}>{f => <p>{t('details.load_failed',f().atMs,f().reason)}</p>}</Show>
      <Show when={sourceOf(h,song)?.available === false}>{t('library.source_not_connected',String(cell(h,song,'Source')))}</Show>
      <For each={more()?.problems}>{problem => <p>{problem}</p>}</For>
      <Show when={more() && !failure() && !more()?.problems.length}>{t('details.no_problems_found_song')}</Show>
      {more()?.textError}
    </section></div>
    <Show when={more()?.text}>{text => <details><summary>{t('details.txt_file')}</summary>
      <button onClick={() => run(() => navigator.clipboard.writeText(text()))}>{t('details.copy')}</button>
      <pre>{text()}</pre></details>}</Show>
    <footer>
      <Show when={song.chart}><button onClick={() => run(() => h.showSongInFolder(song.id))}>{t('app.show_in_folder')}</button></Show>
      <Show when={more()?.usdbId || song.sourceId === 'usdb'}><button onClick={() => run(() => h.openSongOnUsdb(song.id))}>{t('details.open_usdb')}</button></Show>
      <Show when={more()?.youtubeId}><button onClick={() => run(() => h.openSongOnYoutube(song.id))}>{t('details.open_youtube')}</button></Show>
      <Actions {...p} details />
    </footer>
  </>;
}
