import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';
import { chartOf } from '../score-chart.ts';
import { noteOf, percent, sessionName, slotsFor, whenText } from '../sessions.ts';
import type { SessionSummaryView, SessionView, SessionsHost, SungSong } from '../sessions-host.ts';
import type { Page } from '../texts.ts';
import { PageContext, usePage } from './context.tsx';
import { IconButton } from './controls.tsx';
import { Dialog } from './dialog.tsx';
import { Icon } from './icon.tsx';
import { ScoreChart } from './score-chart.tsx';

export interface SessionSummaryProps {
  readonly page: Page;
  readonly session: SessionView;
  readonly host: Pick<SessionsHost, 'summaryOf'>;
  readonly close: () => void;
}

/** A session as it is when this opens: its best result, how everyone did, and the songs in the order sung. */
export function SessionSummary(props: SessionSummaryProps) {
  const [summary, setSummary] = createSignal<SessionSummaryView | null>(null);
  onSettled(() => {
    let gone = false;
    props.host.summaryOf(props.session.id).then(found => gone || setSummary(() => found), error => {
      if (gone) return;
      props.page.failed(error);
      props.close();
    });
    return () => void (gone = true);
  });
  return (
    <PageContext value={props.page}>
      <Show when={summary()}>{found => <Summary session={props.session} summary={found()} close={props.close} />}</Show>
    </PageContext>
  );
}

function Summary(props: { session: SessionView; summary: SessionSummaryView; close: () => void }) {
  const { t } = usePage();
  const name = () => sessionName(t, props.session);
  const slots = createMemo(() => slotsFor(props.summary.scores.people));
  /** One song is a column of dots: the list says it better. */
  const hasChart = () => props.summary.scores.songs.length > 1;
  const chart = createMemo(() => chartOf(t, props.summary.scores, slots()));
  return (
    <Dialog class="ukd-summary" name={name()} close={props.close} enterCloses>
      <header>
        <Icon name="trophy" class="ukd-trophy ukd-large" />
        <div class="ukd-grow">
          <h3 class="title" tabindex={-1}>{name()}</h3>
          <p class="muted">{whenText(t, props.session, props.summary.songs.length)}</p>
        </div>
        <IconButton icon="close" name={t('window.close')} onClick={() => props.close()} />
      </header>
      <div class="ukd-dialog-body">
        <Show when={props.summary.best}>
          {best => (
            <section class="card ukd-best">
              <strong>{percent(best().share)}</strong>
              <div>
                <p class="label">{t('session.summary_best')}</p>
                <p class="ukd-best-name ellipsis">{best().displayName}</p>
                <p class="muted ellipsis">{best().title} — {best().artist}</p>
                <p class="muted small">{t('session.points', best().score)}</p>
              </div>
            </section>
          )}
        </Show>
        <Show when={hasChart()}><ScoreChart model={chart()} name={t('chart.title')} height={220} /></Show>
        <Show when={props.summary.singers.length}>
          <table class="ukd-scores">
            <thead>
              <tr>
                <th class="label">{t('session.summary_singers')}</th>
                <th class="label">{t('session.summary_count')}</th>
                <th class="label">{t('session.summary_average')}</th>
                <th class="label">{t('session.summary_top')}</th>
              </tr>
            </thead>
            <tbody>
              <For each={props.summary.singers}>
                {singer => (
                  <tr>
                    <th>
                      <div class="ukd-person">
                        <Show when={hasChart() && slots().get(singer.personKey)}>{slot => <LineKey slot={slot()} />}</Show>
                        <span class="ellipsis">{singer.displayName}</span>
                      </div>
                    </th>
                    <td>{singer.songs}</td>
                    <td><strong>{percent(singer.average)}</strong></td>
                    <td class="muted">{percent(singer.best)}</td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </Show>
        <section>
          <p class="label">{t('session.summary_songs')}</p>
          <Show when={props.summary.songs.length} fallback={<p class="muted">{t('session.summary_empty')}</p>}>
            <ol class="ukd-sung"><For each={props.summary.songs}>{(song, i) => <Song song={song} number={i() + 1} />}</For></ol>
          </Show>
        </section>
        <p class="muted small">{t('session.summary_counted')}</p>
      </div>
    </Dialog>
  );
}

/** Grey while that line is not drawn. */
export function LineKey(props: { slot: number | undefined }) {
  return <i class="ukd-line-key" style={props.slot === undefined ? {} : { background: `var(--ukd-chart-${props.slot})` }} />;
}

function Song(props: { song: SungSong; number: number }) {
  const { t } = usePage();
  const at = () => new Date(props.song.startedAtUtc);
  const time = () => [at().getHours(), at().getMinutes()].map(part => String(part).padStart(2, '0')).join(':');
  return (
    <li class={{ 'ukd-no-play': !props.song.countsAsPlay }}>
      <span class="muted">{props.number}</span>
      <span class="muted">{time()}</span>
      <div>
        <p class="ukd-strong ellipsis">{props.song.title}</p>
        <p class="muted ukd-artist ellipsis">{props.song.artist}</p>
        <Show when={noteOf(t, props.song)}>{note => <p class="muted small ukd-note">{note()}</p>}</Show>
      </div>
      <div class="ukd-singers">
        <For each={props.song.singers} fallback={<span class="muted ukd-artist">{t('session.summary_no_singers')}</span>}>
          {singer => (
            <span class={['ukd-score', { best: singer.isBest }]}>
              <Show when={singer.isBest}><Icon name="trophy" class="sm ukd-trophy" /></Show>
              <span class="ellipsis">{singer.displayName}</span>
              <strong>{percent(singer.share)}</strong>
            </span>
          )}
        </For>
      </div>
    </li>
  );
}
