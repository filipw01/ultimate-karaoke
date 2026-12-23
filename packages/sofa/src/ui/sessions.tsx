import { For, Show } from 'solid-js';
import { sessionName } from '../sessions.ts';
import type { SessionView, SessionsHost, SessionsView } from '../sessions-host.ts';
import type { Page } from '../texts.ts';
import { PageContext, usePage } from './context.tsx';
import { Icon } from './icon.tsx';

export interface SessionsProps {
  readonly page: Page;
  readonly view: SessionsView;
  readonly host: SessionsHost;
  /** What goes over the window, with this panel still open behind it. */
  readonly window: {
    /** `SessionSummary` of this one. */
    readonly openSummary: (sessionId: number) => void;
    /** `ScoreCharts`. */
    readonly openCharts: () => void;
    /** The question first, then the evening ends and its summary comes up. */
    readonly askEnd: () => void;
    /** The question first, then a past session is removed with its scores. */
    readonly askRemove: (sessionId: number) => void;
  };
}

/** The party's session and what is kept of earlier sessions. Who sings at which microphone is set in Settings › Microphones and on the phones. */
export function Sessions(props: SessionsProps) {
  return (
    <PageContext value={props.page}>
      <Panel {...props} />
    </PageContext>
  );
}

function Panel(props: SessionsProps) {
  const { t, tip } = usePage();
  return (
    <div class="ukd-panel">
      <div class="ukd-actions">
        <span title={tip(t('session.charts_tip'))}>
          <button type="button" class="button" disabled={!props.view.hasScores} onClick={() => props.window.openCharts()}>
            <Icon name="chart" class="md" />
            {t('session.charts')}
          </button>
        </span>
      </div>

      <section class="card">
        <span class="label">{t('session.title')}</span>
        <Show when={props.view.open} fallback={<Start />}>
          {session => <Open session={session()} openSummary={props.window.openSummary} askEnd={props.window.askEnd} />}
        </Show>
      </section>

      <section class="card">
        <span class="label">{t('session.past')}</span>
        <div>
          <For each={props.view.past} keyed={session => session.id} fallback={<p class="muted ukd-artist">{t('session.no_past')}</p>}>
            {session => (
              <div class="ukd-row">
                <button type="button" class="ukd-past" title={tip(t('session.open_summary_tip'))} onClick={() => props.window.openSummary(session().id)}>
                  <span class="ukd-grow">
                    <span class="ukd-strong ellipsis">{sessionName(t, session())}</span>
                    <span class="muted small ellipsis">{t('session.past_detail', Date.parse(session().startedAtUtc), session().songs)}</span>
                  </span>
                  <Icon name="trophy" class="md" />
                </button>
                <button
                  type="button" class="button ukd-small" data-do="remove-session" aria-label={t('session.remove_named', sessionName(t, session()))}
                  onClick={() => props.window.askRemove(session().id)}
                >
                  {t('session.remove')}
                </button>
              </div>
            )}
          </For>
        </div>
      </section>
    </div>
  );
}

/** None is open: the next song opens one. */
function Start() {
  const { t } = usePage();
  return <p class="muted small">{t('session.none_open')}</p>;
}

/** It ends by hand, or by itself after six hours without a song. */
function Open(props: { session: SessionView; openSummary: (sessionId: number) => void; askEnd: () => void }) {
  const { t, tip } = usePage();
  return (
    <>
      <div class="ukd-head">
        <i class="ukd-dot ukd-running" />
        <div class="ukd-grow">
          <p class="ukd-strong ellipsis">{sessionName(t, props.session)}</p>
          <p class="muted small">{t('session.open_detail', Date.parse(props.session.startedAtUtc), props.session.songs)}</p>
        </div>
      </div>
      <div class="ukd-actions ukd-session-actions">
        <button type="button" class="button" title={tip(t('session.summary_so_far_tip'))} onClick={() => props.openSummary(props.session.id)}>
          <Icon name="trophy" class="md" />
          {t('session.summary')}
        </button>
        <button type="button" class="button" data-do="end-evening" onClick={() => props.askEnd()}>{t('session.end')}</button>
      </div>
    </>
  );
}

/** For the line under the library: a session is running. Opens the panel. */
export function SessionPill(props: { page: Page; session: SessionView; openPanel: () => void }) {
  const name = () => sessionName(props.page.t, props.session);
  return (
    <button
      type="button" class="ukd-session-pill" title={props.page.tip(props.page.t('session.running_tip', name(), props.session.songs))} onClick={() => props.openPanel()}
    >
      <i class="ukd-dot ukd-running" />
      <Icon name="sessions" class="sm" />
      <span class="ellipsis">{name()} · {props.session.songs}</span>
    </button>
  );
}
