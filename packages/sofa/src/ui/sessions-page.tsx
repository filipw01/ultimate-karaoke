import type { JSX } from '@solidjs/web';
import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';
import { chartOf } from '../score-chart.ts';
import { MAX_LINES, eveningName, noteOf, percent, slotsFor, songsText, withPerson } from '../sessions.ts';
import type { Slots } from '../sessions.ts';
import type { ScoreLines, SessionSummaryView, SessionView, SessionsHost, SessionsView, SungSong } from '../sessions-host.ts';
import type { Page } from '../texts.ts';
import { moveByArrows } from './arrows.ts';
import { PageContext, usePage } from './context.tsx';
import { fades } from './fades.ts';
import { Icon } from './icon.tsx';
import { ScoreChart } from './score-chart.tsx';

/** `all`: every evening together, as lines over time. */
export type Evening = 'all' | number;

export interface SessionsPageProps {
  readonly page: Page;
  readonly view: SessionsView;
  readonly host: Pick<SessionsHost, 'summaryOf' | 'scoreLines'>;
  /** What is on screen. undefined: this evening, else the latest one. */
  readonly evening: Evening | undefined;
  readonly choose: (evening: Evening) => void;
  /** This evening has just ended (docs/ui, rule 19): it alone is on the page, until `done`. */
  readonly ended?: number | undefined;
  readonly done: () => void;
  /** The questions come first. */
  readonly askEnd: () => void;
  readonly askRemove: (sessionId: number) => void;
  readonly toSongs: () => void;
}

/** The place "Singing sessions" (docs/ui/tv-sessions.html): the evenings on the left, the chosen one on the right. */
export function SessionsPage(props: SessionsPageProps) {
  return (
    <PageContext value={props.page}>
      <Evenings {...props} />
    </PageContext>
  );
}

const timeOf = (t: Page['t'], { startedAtUtc, endedAtUtc }: SessionView) =>
  (endedAtUtc === null ? t('session.since', Date.parse(startedAtUtc)) : t('session.from_to', Date.parse(startedAtUtc), Date.parse(endedAtUtc)));

function Evenings(props: SessionsPageProps) {
  const { t } = usePage();
  let root!: HTMLDivElement;
  const evenings = createMemo(() => [...(props.view.open ? [props.view.open] : []), ...props.view.past]);
  const ended = createMemo(() => evenings().find(one => one.id === props.ended));
  /** One that was removed gives its place to the one that follows. */
  const evening = createMemo((): Evening | undefined => {
    const wanted = props.evening;
    if (wanted === 'all' && props.view.hasScores) return 'all';
    return evenings().some(one => one.id === wanted) ? wanted : evenings()[0]?.id ?? (props.view.hasScores ? 'all' : undefined);
  });
  const session = createMemo(() => ended() ?? evenings().find(one => one.id === evening()));
  const nameOf = (one: SessionView) => (one.endedAtUtc === null && !one.name ? t('session.tonight') : eveningName(t, one));
  return (
    <div class={['ukp-page ukp-sessions', { 'ukp-ended': !!ended() }]} ref={el => (root = el)} onKeyDown={event => moveByArrows(event, root)}>
      <Show when={evening() !== undefined} fallback={<Nothing toSongs={props.toSongs} />}>
        <Show when={!ended()}>
          <nav class="ukp-evenings" aria-label={t('panel.Sessions')} ref={fades}>
            <Show when={props.view.hasScores}>
              <Choice id="all" name={t('session.all_evenings')} detail={t('session.over_time_short')} chosen={evening() === 'all'} choose={props.choose} />
            </Show>
            <For each={evenings()} keyed={one => one.id}>
              {one => (
                <Choice
                  id={one().id} name={nameOf(one())} live={one().endedAtUtc === null} chosen={evening() === one().id} choose={props.choose}
                  detail={[one().endedAtUtc === null && timeOf(t, one()), songsText(t, one().songs)].filter(Boolean).join(' · ')}
                />
              )}
            </For>
          </nav>
        </Show>
        <Show when={session()} fallback={<OverTime {...props} />}>
          {one => (
            <OneEvening
              session={one()} host={props.host} name={ended() ? eveningName(t, one()) : nameOf(one())} over={ended() && t('session.was')}
              button={
                <Show
                  when={ended()}
                  fallback={
                    <Show
                      when={one().endedAtUtc === null}
                      fallback={
                        <button type="button" class="ukp-pill ukp-red" data-do="remove-session" onClick={() => props.askRemove(one().id)}>
                          <Icon name="bin" />{t('session.remove')}
                        </button>
                      }
                    >
                      <button type="button" class="ukp-pill" data-do="end-evening" onClick={() => props.askEnd()}>{t('session.end')}</button>
                    </Show>
                  }
                >
                  <button type="button" class="ukp-pill ukp-big on" data-do="done" ref={el => queueMicrotask(() => el.focus())} onClick={() => props.done()}>{t('session.done')}</button>
                </Show>
              }
            />
          )}
        </Show>
      </Show>
    </div>
  );
}

/** Up and Down go through the evenings: the one in focus is the one on screen. */
function Choice(props: { id: Evening; name: string; detail: string; live?: boolean; chosen: boolean; choose: (evening: Evening) => void }) {
  return (
    <button
      type="button" class="ukp-evening" data-evening={props.id} aria-current={props.chosen ? 'true' : undefined}
      onFocus={() => props.chosen || props.choose(props.id)} onClick={() => props.choose(props.id)}
    >
      <b><Show when={props.live}><i class="ukp-live" /></Show>{props.name}</b>
      <small>{props.detail}</small>
    </button>
  );
}

function Nothing(props: { toSongs: () => void }) {
  const { t } = usePage();
  return (
    <div class="ukp-nothing">
      <h2>{t('session.none_title')}</h2>
      <p>{t('session.none_about')}</p>
      <button type="button" class="ukp-pill ukp-big on" data-do="songs" onClick={() => props.toSongs()}>{t('session.choose_song')}</button>
    </div>
  );
}

/** What was asked for last, when it is there; the one before stays until then, so nothing blinks. */
function createAnswer<Asked, Answer>(asked: () => Asked, ask: (asked: Asked) => Promise<Answer>): () => { readonly asked: Asked; readonly answer: Answer } | null {
  const { failed } = usePage();
  const [found, setFound] = createSignal<{ readonly asked: Asked; readonly answer: Answer } | null>(null);
  createEffect(asked, now => {
    let gone = false;
    ask(now).then(answer => void (gone || setFound(() => ({ asked: now, answer }))), error => gone || failed(error));
    return () => void (gone = true);
  });
  return found;
}

function OneEvening(props: { session: SessionView; host: SessionsPageProps['host']; name: string; over: string | undefined; button: JSX.Element }) {
  const { t } = usePage();
  // Asked again when a song was added to it
  const wanted = createMemo(() => ({ id: props.session.id, songs: props.session.songs, host: props.host }), { equals: (a, b) => a.id === b.id && a.songs === b.songs });
  const found = createAnswer(wanted, ({ id, host }) => host.summaryOf(id));
  return (
    <section class="ukp-one" aria-busy={found()?.asked === wanted() ? undefined : 'true'}>
      <header>
        <div>
          <Show when={props.over}>{over => <span class="ukp-label">{over()}</span>}</Show>
          <h2>{props.name}</h2>
          <p>{timeOf(t, props.session)} · {songsText(t, props.session.songs)}</p>
        </div>
        {props.button}
      </header>
      <Show when={found()}>{found => <Summary summary={found().answer} />}</Show>
    </section>
  );
}

function Summary(props: { summary: SessionSummaryView }) {
  const { t } = usePage();
  const slots = createMemo(() => slotsFor(props.summary.scores.people));
  /** One song is a column of dots: the list says it better. */
  const hasChart = () => props.summary.scores.songs.length > 1;
  const chart = createMemo(() => chartOf(t, props.summary.scores, slots()));
  return (
    <div class="ukp-columns">
      <div class="ukp-column">
        <Show when={props.summary.best}>
          {best => (
            <div class="ukp-card ukp-best">
              <strong>{percent(best().share)}</strong>
              <div>
                <span class="ukp-label">{t('session.summary_best')} · {t('session.points', best().score)}</span>
                <p title={best().artist}><b>{best().displayName}</b> · {best().title}</p>
              </div>
            </div>
          )}
        </Show>
        <Show when={hasChart()}><div class="ukp-chart"><ScoreChart model={chart()} name={t('chart.title')} /></div></Show>
        <Show when={props.summary.singers.length}>
          <People people={props.summary.singers.map(({ personKey, displayName, songs, average, best }) => ({ personKey, displayName, songs, average, best }))} slots={hasChart() ? slots() : undefined} />
        </Show>
      </div>
      <div class="ukp-column">
        <span class="ukp-label">{t('session.summary_songs')}</span>
        <Show when={props.summary.songs.length} fallback={<p>{t('session.summary_empty')}</p>}>
          <ol class="ukp-sung" tabindex={0} data-scrolls ref={fades} aria-label={t('session.summary_songs')}>
            <For each={props.summary.songs}>{(song, i) => <Song song={song} number={i() + 1} />}</For>
          </ol>
          <p class="ukp-hint">{t('session.percent_hint')}</p>
        </Show>
      </div>
    </div>
  );
}

interface Person {
  readonly personKey: string;
  readonly displayName: string;
  readonly songs: number;
  readonly average: number | null;
  readonly best: number | null;
  readonly latest?: number;
}

/** The chart's legend as well. With `change`, a press on a name draws its line or takes it away. */
function People(props: { people: readonly Person[]; slots: Slots | undefined; latest?: boolean; change?: (personKey: string, on: boolean) => void }) {
  const { t, tip } = usePage();
  const name = (person: () => Person) => (
    <>
      <Show when={props.slots}>
        {slots => <i class="ukp-key" style={slots().has(person().personKey) ? { background: `var(--ukd-chart-${slots().get(person().personKey)})` } : {}} />}
      </Show>
      <span>{person().displayName}</span>
    </>
  );
  return (
    <div class="ukp-people" data-scrolls tabindex={props.change ? undefined : 0} ref={fades}>
      <table>
        <thead>
          <tr>
            <th>{t('session.summary_singers')}</th>
            <th>{t('session.summary_count')}</th>
            <th>{t('session.summary_average')}</th>
            <th>{t('session.summary_top')}</th>
            <Show when={props.latest}><th>{t('chart.latest')}</th></Show>
          </tr>
        </thead>
        <tbody>
          <For each={props.people} keyed={person => person.personKey}>
            {person => {
              const isDrawn = () => !!props.slots?.has(person().personKey);
              return (
                <tr>
                  <th>
                    <Show when={props.change} fallback={<span class="ukp-person">{name(person)}</span>}>
                      {change => (
                        <button
                          type="button" class="ukp-person" aria-pressed={isDrawn() ? 'true' : 'false'} title={tip(t('chart.show_tip'))}
                          disabled={!isDrawn() && (props.slots?.size ?? 0) >= MAX_LINES} onClick={() => change()(person().personKey, !isDrawn())}
                        >
                          {name(person)}
                        </button>
                      )}
                    </Show>
                  </th>
                  <td>{person().songs}</td>
                  <td><b>{percent(person().average)}</b></td>
                  <td>{percent(person().best)}</td>
                  <Show when={props.latest}><td>{percent(person().latest ?? null)}</td></Show>
                </tr>
              );
            }}
          </For>
        </tbody>
      </table>
    </div>
  );
}

function Song(props: { song: SungSong; number: number }) {
  const { t } = usePage();
  const time = () => {
    const at = new Date(props.song.startedAtUtc);
    return [at.getHours(), at.getMinutes()].map(part => String(part).padStart(2, '0')).join(':');
  };
  return (
    <li class={{ 'ukp-short': !props.song.countsAsPlay }}>
      <small>{props.number}</small>
      <small>{time()}</small>
      <div>
        <b title={props.song.artist}>{props.song.title}</b>
        <p>
          <For each={props.song.singers} fallback={<span>{t('session.summary_no_singers')}</span>}>
            {singer => (
              <span>
                <Show when={singer.isBest}><Icon name="trophy" class="ukp-cup" /></Show>
                {singer.displayName} <b>{percent(singer.share)}</b>
              </span>
            )}
          </For>
          <Show when={noteOf(t, props.song)}>{note => <span>{note()}</span>}</Show>
        </p>
      </div>
    </li>
  );
}

/** Every singer's score on every song ever sung. */
function OverTime(props: SessionsPageProps) {
  const { t } = usePage();
  const [slots, setSlots] = createSignal<Slots>(new Map());
  const wanted = createMemo(() => [props.view.open, ...props.view.past].map(one => one && `${one.id} ${one.songs}`).join());
  const { host } = props;
  const found = createAnswer(wanted, async () => {
    const lines: ScoreLines = await host.scoreLines(null);
    setSlots(before => slotsFor(lines.people, before));
    return lines;
  });
  const chart = createMemo(() => {
    const lines = found()?.answer;
    return lines?.songs.length ? chartOf(t, lines, slots()) : null;
  });
  return (
    <section class="ukp-one ukp-over">
      <header>
        <div>
          <h2>{t('session.over_time')}</h2>
          <p>{t('session.over_time_hint')}</p>
        </div>
      </header>
      <Show when={chart()} fallback={<Show when={found()}><p>{t('chart.empty')}</p></Show>}>
        {model => (
          <div class="ukp-column">
            <div class="ukp-chart"><ScoreChart model={model()} name={t('chart.title')} /></div>
            <People
              latest slots={slots()} change={(personKey, on) => setSlots(before => withPerson(before, personKey, on))}
              people={(found()?.answer.people ?? []).map(person => ({ ...person, songs: person.points.length }))}
            />
          </div>
        )}
      </Show>
    </section>
  );
}
