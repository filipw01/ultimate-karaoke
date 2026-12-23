import { For, Show, createEffect, createSignal, untrack } from 'solid-js';
import { usePage, useRun } from '../ui/context.tsx';
import { fades } from '../ui/fades.ts';
import { Icon } from '../ui/icon.tsx';
import { Question } from '../ui/question.tsx';
import type { Entry } from './host.ts';
import type { Named, Person, PlaceHost } from './place-host.ts';
import { parts, toggled } from './singers.ts';
import { Mark, SingersChoice } from './singers-choice.tsx';
import { isSame } from './words.ts';

const DRAGGED = 'application/x-queue';

/** Tonight's songs beside the list: what a phone asks for, what comes in which order and who sings it, and who sings new songs. */
export function TonightCard(props: { host: PlaceHost; opened: number | undefined; open: (entry: number | undefined) => void }) {
  const { t } = usePage();
  const run = useRun();
  const h = props.host;
  const [asks, setAsks] = createSignal(false);
  const [choosesNew, setChoosesNew] = createSignal(false);
  const queue = () => h.party().queue;
  let card!: HTMLElement;
  /** A row that moves, or goes, takes the focus with it: back to the same button, else to the row that came in its place. */
  let last: { id: number; at: number; act: string } | undefined;
  createEffect(
    () => queue().map(entry => entry.id).join(),
    () => {
      if (!last) return;
      const { id, at, act } = last;
      last = undefined;
      const row = card.querySelector(`[data-entry="${id}"]`);
      const button = row?.querySelector<HTMLButtonElement>(`[data-do="${act}"]`);
      const to = button && !button.disabled ? button : row?.querySelector('button') ?? card.querySelectorAll('[data-entry]')[Math.min(at, untrack(queue).length - 1)]?.querySelector('button');
      (to ?? card.querySelector<HTMLElement>('[data-do="new-songs"]'))?.focus();
    },
    { defer: true },
  );
  const act = (entry: Entry, at: number, name: string, command: () => unknown) => {
    last = { id: entry.id, at, act: name };
    run(async () => void (await command()));
  };
  const nameNew = () => h.party().newSongsFor.filter(id => h.activePlayers().includes(id)).map(id => h.playerName(id)).join(', ');
  return (
    <aside class="ukp-card ukp-tonight" ref={el => (card = el)} aria-label={t('book.tonight')}>
      <header>
        <h2>{t('songs.tonight', queue().length)}</h2>
        <Show when={queue().length}><button type="button" class="ukp-pill" data-do="clear-queue" onClick={() => setAsks(true)}>{t('songs.clear')}</button></Show>
      </header>
      <div class="ukp-entries" ref={fades}>
        <For each={h.party().requests} keyed={request => request.id}>
          {request => (
            <article class="ukp-entry open" data-request={request().id}>
              <span class="ukp-label">{t('songs.asks_for', request().guest?.name ?? '')}</span>
              <b>{request().song.title}</b>
              <small>{request().song.artist}</small>
              <Show when={request().song.unavailable}>{why => <small class="ukp-bad">{why()}</small>}</Show>
              <div class="ukp-pills">
                <button type="button" class="ukp-pill" data-do="take" onClick={() => run(async () => void (await h.acceptRequest(request().id)))}>{t('songs.take')}</button>
                <button type="button" class="ukp-pill ukp-quiet" data-do="refuse" onClick={() => run(async () => void (await h.dismissRequest(request().id)))}>{t('songs.refuse')}</button>
              </div>
            </article>
          )}
        </For>
        <Show when={!queue().length && !h.party().requests.length}><p class="ukp-soft">{t('songs.nothing_yet')}</p></Show>
        <For each={queue()} keyed={entry => entry.id}>
          {(entry, at) => (
            <article
              class={['ukp-entry', { open: props.opened === entry().id }]} data-entry={entry().id} draggable="true"
              onDragStart={event => event.dataTransfer?.setData(DRAGGED, String(entry().id))}
              onDragOver={event => event.preventDefault()}
              onDrop={event => {
                event.preventDefault();
                const id = Number(event.dataTransfer?.getData(DRAGGED));
                if (queue().some(one => one.id === id)) run(async () => void (await h.moveInQueue(id, at())));
              }}
            >
              <button type="button" class="ukp-track" aria-expanded={props.opened === entry().id ? 'true' : 'false'} onClick={() => props.open(props.opened === entry().id ? undefined : entry().id)}>
                <b>{at() + 1}. {entry().song.title}</b>
                <Show when={entry().guest}>{guest => <small>{t('songs.asked_by', guest().name)}</small>}</Show>
                <Show when={entry().song.unavailable} fallback={<Singing host={h} entry={entry()} />}>{why => <small class="ukp-bad">{why()}</small>}</Show>
              </button>
              <Show when={props.opened === entry().id}>
                <Moves
                  host={h} entry={entry()} isFirst={at() === 0} isLast={at() === queue().length - 1}
                  up={() => act(entry(), at(), 'up', () => h.moveInQueue(entry().id, at() - 1))}
                  down={() => act(entry(), at(), 'down', () => h.moveInQueue(entry().id, at() + 1))}
                  remove={() => act(entry(), at(), '', () => h.removeFromQueue(entry().id))}
                />
              </Show>
            </article>
          )}
        </For>
      </div>
      <footer>
        <button type="button" class="ukp-new" data-do="new-songs" aria-expanded={choosesNew() ? 'true' : 'false'} onClick={() => setChoosesNew(open => !open)}>
          <span class="ukp-label">{t('party.new_songs_for')}</span>
          <Show when={!choosesNew()}><b>{nameNew() || t('party.everyone')} ›</b></Show>
        </button>
        <Show when={choosesNew()}>
          <div class="ukp-pills">
            <button type="button" class="ukp-pill" aria-pressed={h.party().newSongsFor.length ? 'false' : 'true'} onClick={() => run(async () => void (await h.setNewSongsFor([])))}>{t('party.everyone')}</button>
            <For each={h.activePlayers()}>
              {id => (
                <button
                  type="button" class="ukp-pill" data-player={id} aria-pressed={h.party().newSongsFor.includes(id) ? 'true' : 'false'}
                  onClick={() => run(async () => void (await h.setNewSongsFor(toggled(h.party().newSongsFor, h.activePlayers(), id))))}
                >
                  {h.playerName(id)}
                </button>
              )}
            </For>
          </div>
        </Show>
      </footer>
      <Show when={asks()}>
        <Question
          title={t('songs.clear_title')} goes={t('songs.clear_goes')} stays={t('songs.clear_stays')} no={t('songs.keep')} yes={t('songs.clear')} close={() => setAsks(false)}
          act={() => {
            last = { id: -1, at: 0, act: '' };
            run(async () => void (await h.clearQueue()));
          }}
        />
      </Show>
    </aside>
  );
}

const personOf = (host: PlaceHost, { who }: Named): Person => host.people().find(one => isSame(one.who, who)) ?? { who, name: 'name' in who ? who.name : host.playerName(who.voice) };

function Singing(props: { host: PlaceHost; entry: Entry }) {
  const { t } = usePage();
  const labels = () => parts(t, ...(props.entry.song.voiceNames ?? []));
  return (
    <span class="ukp-who">
      <For each={props.host.singersOf(props.entry)} fallback={<span>{t('songs.whoever')}</span>}>
        {one => (
          <span>
            <Mark person={personOf(props.host, one)} /> {personOf(props.host, one).name}
            <Show when={props.entry.song.isDuet && (one.voice === 0 || one.voice === 1)}>{` · ${labels()[one.voice!]}`}</Show>
          </span>
        )}
      </For>
    </span>
  );
}

function Moves(props: { host: PlaceHost; entry: Entry; isFirst: boolean; isLast: boolean; up: () => void; down: () => void; remove: () => void }) {
  const { t } = usePage();
  const run = useRun();
  const [chooses, setChooses] = createSignal(false);
  return (
    <>
      <div class="ukp-pills">
        <button type="button" class="ukp-round" data-do="up" aria-label={t('queue.move_up')} disabled={props.isFirst} onClick={() => props.up()}><Icon name="up" /></button>
        <button type="button" class="ukp-round" data-do="down" aria-label={t('queue.move_down')} disabled={props.isLast} onClick={() => props.down()}><Icon name="down" /></button>
        <button type="button" class="ukp-pill" data-do="who" aria-pressed={chooses() ? 'true' : 'false'} onClick={() => setChooses(now => !now)}>{t('songs.who')}</button>
        <button type="button" class="ukp-round" data-do="remove" aria-label={t('queue.remove')} onClick={() => props.remove()}><Icon name="close" /></button>
      </div>
      <Show when={chooses()}>
        <SingersChoice
          host={props.host} isDuet={props.entry.song.isDuet} voiceNames={props.entry.song.voiceNames} chosen={props.host.singersOf(props.entry)}
          choose={singers => run(async () => void (await props.host.setSingers(props.entry, singers)))}
        />
      </Show>
    </>
  );
}
