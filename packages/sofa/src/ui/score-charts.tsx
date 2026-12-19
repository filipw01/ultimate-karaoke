import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';
import { chartOf } from '../score-chart.ts';
import { MAX_LINES, percent, sessionName, slotsFor, withPerson } from '../sessions.ts';
import type { Slots } from '../sessions.ts';
import type { ScoreLines, SessionsHost, SessionsView } from '../sessions-host.ts';
import type { Page } from '../texts.ts';
import { PageContext, usePage } from './context.tsx';
import { Dropdown, IconButton } from './controls.tsx';
import { Dialog } from './dialog.tsx';
import { Icon } from './icon.tsx';
import { ScoreChart } from './score-chart.tsx';
import { LineKey } from './session-summary.tsx';

export interface ScoreChartsProps {
  readonly page: Page;
  readonly view: SessionsView;
  readonly host: Pick<SessionsHost, 'scoreLines'>;
  readonly close: () => void;
}

/** Every singer's score on every song, for all songs or one session. The table is the chart's legend and says who is drawn. */
export function ScoreCharts(props: ScoreChartsProps) {
  return (
    <PageContext value={props.page}>
      <Charts {...props} />
    </PageContext>
  );
}

const ALL = 'all';

function Charts(props: ScoreChartsProps) {
  const { t, tip, failed } = usePage();
  const [range, setRange] = createSignal(ALL);
  const [scores, setScores] = createSignal<ScoreLines | null>(null);
  const [slots, setSlots] = createSignal<Slots>(new Map());
  createEffect(range, wanted => {
    // The chart before stays until this one is here
    let gone = false;
    props.host.scoreLines(wanted === ALL ? null : Number(wanted)).then(found => {
      if (gone) return;
      setSlots(before => slotsFor(found.people, before));
      setScores(() => found);
    }, error => gone || failed(error));
    return () => void (gone = true);
  });
  const ranges = () => [
    { value: ALL, label: t('chart.all_songs') },
    ...[...(props.view.open ? [props.view.open] : []), ...props.view.past].map(session => ({ value: String(session.id), label: sessionName(t, session) })),
  ];
  const chart = createMemo(() => {
    const found = scores();
    return found?.songs.length ? chartOf(t, found, slots()) : null;
  });
  return (
    <Dialog class="ukd-charts" name={t('chart.title')} close={props.close}>
      <header>
        <Icon name="chart" />
        <h3 class="title ukd-grow" tabindex={-1}>{t('chart.title')}</h3>
        <div class="ukd-range"><Dropdown name={t('chart.range_tip')} tip={t('chart.range_tip')} options={ranges()} value={range()} change={setRange} /></div>
        <IconButton icon="close" name={t('window.close')} onClick={() => props.close()} />
      </header>
      <div class="ukd-dialog-body">
        <Show when={chart()} fallback={<Show when={scores()}><p class="muted ukd-no-scores">{t('chart.empty')}</p></Show>}>
          {model => (
            <>
              <ScoreChart model={model()} name={t('chart.title')} height={320} />
              <table class="ukd-scores">
                <thead>
                  <tr>
                    <th class="label">{t('chart.singer')}</th>
                    <th class="label">{t('session.summary_count')}</th>
                    <th class="label">{t('session.summary_average')}</th>
                    <th class="label">{t('session.summary_top')}</th>
                    <th class="label">{t('chart.latest')}</th>
                  </tr>
                </thead>
                <tbody>
                  <For each={scores()?.people ?? []}>
                    {person => (
                      <tr>
                        <th>
                          <label class="ukd-person" title={tip(t('chart.show_tip'))}>
                            <input
                              type="checkbox" checked={slots().has(person.personKey)} disabled={!slots().has(person.personKey) && slots().size >= MAX_LINES}
                              onChange={event => {
                                const { checked } = event.currentTarget;
                                setSlots(before => withPerson(before, person.personKey, checked));
                              }}
                            />
                            <LineKey slot={slots().get(person.personKey)} />
                            <span class="ellipsis">{person.displayName}</span>
                          </label>
                        </th>
                        <td>{person.points.length}</td>
                        <td><strong>{percent(person.average)}</strong></td>
                        <td class="muted">{percent(person.best)}</td>
                        <td class="muted">{percent(person.latest)}</td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </>
          )}
        </Show>
        <p class="muted small">{t('chart.hint')}</p>
      </div>
    </Dialog>
  );
}
