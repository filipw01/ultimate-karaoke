import { For, Show, createSignal, onSettled, untrack } from 'solid-js';
import type { Desk } from './songs.tsx';
import type { Entry, SongRow } from './host.ts';
import { swapped, toggled, voicesOf, withVoice } from './singers.ts';

function Players(p: Desk & { ids: number[]; set: (ids: number[]) => void }) {
  const { host:h, page:{t} } = p;
  return <div class="book-players">
    <button aria-pressed={(!p.ids.length) ? 'true' : 'false'} onClick={() => p.set([])}>{t('party.everyone')}</button>
    <For each={h.activePlayers()}>{id =>
      <button aria-pressed={(p.ids.includes(id)) ? 'true' : 'false'} onClick={() => p.set(toggled(p.ids,h.activePlayers(),id))}>{h.playerName(id)}</button>
    }</For>
  </div>;
}

export function Tonight(p: Desk) {
  const { host:h, page:{t}, run } = p;
  const queue = () => h.party().queue;
  const names = (e: Entry) => e.named?.length
    ? e.named.map(n => (n.who.name ?? h.playerName(n.who.voice!)) + (n.voice == null ? '' : ' · '+(n.voice+1))).join(', ')
    : e.singers.map(s => h.playerName(s.playerId)+(e.song.isDuet ? ' · '+(s.voice < 0 ? '1+2' : s.voice+1) : '')).join(', ');
  return <aside>
    <header><h2>{t('book.tonight')} · {queue().length}</h2>
      <button disabled={!queue().length} onClick={() => run(h.clearQueue)}>{t('queue.clear_queue')}</button></header>
    <section>
      <Show when={h.party().requests.length}>
        <h3>{t('queue.requests_title',h.party().requests.length)}</h3>
        <For each={h.party().requests} keyed={r => r.id}>{r =>
          <article><b>{r().song.title} · {r().song.artist}</b><small>{r().guest?.name} {r().song.unavailable}</small>
            <button onClick={() => run(() => h.acceptRequest(r().id))}>{t('queue.add_queue')}</button>
            <button onClick={() => run(() => h.dismissRequest(r().id))}>{t('queue.dismiss')}</button>
          </article>}
        </For>
      </Show>
      <Show when={queue().length} fallback={<p>{t('book.empty')}</p>}><h3>{t('book.next')}</h3></Show>
      <For each={queue()} keyed={e => e.id}>{(e,i) =>
        <article draggable="true" onDragStart={event => event.dataTransfer?.setData('application/x-queue',String(e().id))}
          onDragOver={event => event.preventDefault()} onDrop={event => {
            event.preventDefault();
            const id = event.dataTransfer?.getData('application/x-queue');
            if (id && queue().some(item => item.id === Number(id))) run(() => h.moveInQueue(Number(id),i()));
          }}>
          <button class="track" onClick={() => h.select(e().song.id)}>{i()+1}. {e().song.title}<small>{e().song.artist}</small></button>
          <Show when={e().guest}>{g => <small title={t(g().fromBefore ? 'queue.requested_before_restart' : 'queue.requested_songbook')}>{g().name}</small>}</Show>
          <Show when={e().song.unavailable}><small>{e().song.unavailable}</small></Show>
          <div class="moves">
            <button class="book-who" onClick={() => p.open({entry:e().id})}>{names(e()) || t('party.who_sings')}</button>
            <button aria-label={t('queue.move_up')} disabled={!i()} onClick={() => run(() => h.moveInQueue(e().id,i()-1))}>↑</button>
            <button aria-label={t('queue.move_down')} disabled={i() === queue().length-1} onClick={() => run(() => h.moveInQueue(e().id,i()+1))}>↓</button>
            <button aria-label={t('queue.remove')} onClick={() => run(() => h.removeFromQueue(e().id))}>×</button>
          </div>
        </article>}
      </For>
    </section>
    <h3>{t('party.new_songs_for')}</h3>
    <Players {...p} ids={h.party().newSongsFor} set={ids => run(() => h.setNewSongsFor(ids))}/>
  </aside>;
}

export function Who(p: Desk & { choice: {add: SongRow} | {entry: number} }) {
  const {host:h, page:{t}, choice} = p;
  const entry = () => 'entry' in choice ? h.party().queue.find(e => e.id === choice.entry) : undefined;
  const initial = untrack(entry);
  const song = 'add' in choice ? choice.add : initial!.song;
  const [ids,set] = createSignal(initial?.singers.map(s => s.playerId) ?? untrack(() => h.party().newSongsFor));
  const [voices,assign] = createSignal(voicesOf(initial?.singers ?? []));
  const duet = 'entry' in choice && song.isDuet;
  const [names,setNames] = createSignal([null,null] as (string|null)[]);
  onSettled(() => {
    if (duet) p.run(async () => {
      const details = await h.songDetails(song.id);
      setNames([details?.voice1 ?? null,details?.voice2 ?? null]);
    });
  });
  const singing = () => [...voices().voice1,...voices().voice2];
  const save = () => p.run(async () => {
    if ('add' in choice) await h.enqueue(song.id,ids());
    else await h.setWhoSings(choice.entry,duet ? {players:[...voices().voice1,...voices().voice2],voices:voices()} : {players:ids()});
    p.open();
  });
  return <>
    <h2>{song.title} · {song.artist}</h2><h3>{t('party.who_sings')}</h3>
    <Show when={duet} fallback={<Players {...p} ids={ids()} set={set}/>}>
      <For each={h.activePlayers()}>{id =>
        <div class="book-players"><b>{h.playerName(id)}</b>
          <For each={[0,1,undefined] as const}>{v =>
            <button aria-pressed={(v === 0 ? voices().voice1.includes(id) : v === 1 ? voices().voice2.includes(id) :
              !voices().voice1.includes(id) && !voices().voice2.includes(id)) ? 'true' : 'false'}
              onClick={() => assign(withVoice(voices(),id,v))}>{v === undefined ? t('party.not_singing') : t('book.voice',v+1)+(names()[v] ? ' · '+names()[v] : '')}</button>}
          </For>
        </div>}
      </For>
      <Show when={singing().length === 1}><p>{t('duet.sings_both',h.playerName(singing()[0]!))}</p></Show>
      <button disabled={singing().length < 2} onClick={() => assign(swapped)}>{t('book.swap')}</button>
    </Show>
    <footer><button class="go" disabled={'entry' in choice && !entry()} onClick={save}>{t('add' in choice ? 'library.add_queue' : 'book.apply')}</button></footer>
  </>;
}
