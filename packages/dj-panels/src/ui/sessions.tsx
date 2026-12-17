import { For, Show, createEffect } from 'solid-js';
import { MAX_SESSION_NAME, MAX_SINGER_NAME, adopted, sessionName } from '../sessions.ts';
import type { SessionView, SessionsHost, SessionsView, SingerSlot } from '../sessions-host.ts';
import type { Page } from '../texts.ts';
import { PageContext, usePage, useRun } from './context.ts';
import { StartStop } from './controls.tsx';
import { Icon } from './icon.tsx';

export interface SessionsProps {
  readonly page: Page;
  readonly view: SessionsView;
  readonly host: SessionsHost;
  /** What goes over the DJ's window, with this panel still open behind it. */
  readonly window: {
    /** `SessionSummary` of this one. */
    readonly openSummary: (sessionId: number) => void;
    /** `ScoreCharts`. */
    readonly openCharts: () => void;
  };
}

/** The party's session, who sings at which microphone, and what is kept of earlier sessions. */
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
        <Show when={props.view.open} fallback={<Start host={props.host} />}>
          {session => <Open session={session()} host={props.host} openSummary={props.window.openSummary} />}
        </Show>
      </section>

      <section class="card">
        <span class="label">{t('session.singers')}</span>
        <p class="muted small">{t('session.singers_hint')}</p>
        <For each={props.view.singers} keyed={singer => singer.playerId} fallback={<p class="muted ukd-artist">{t('session.no_singers')}</p>}>
          {singer => <Singer singer={singer()} host={props.host} />}
        </For>
      </section>

      <section class="card">
        <span class="label">{t('session.past')}</span>
        <div>
          <For each={props.view.past} keyed={session => session.id} fallback={<p class="muted ukd-artist">{t('session.no_past')}</p>}>
            {session => (
              <button type="button" class="ukd-past" title={tip(t('session.open_summary_tip'))} onClick={() => props.window.openSummary(session().id)}>
                <span class="ukd-grow">
                  <span class="ukd-strong ellipsis">{sessionName(t, session())}</span>
                  <span class="muted small ellipsis">{t('session.past_detail', Date.parse(session().startedAtUtc), session().songs)}</span>
                </span>
                <Icon name="trophy" class="md" />
              </button>
            )}
          </For>
        </div>
      </section>
    </div>
  );
}

function Start(props: { host: SessionsHost }) {
  const { t } = usePage();
  const run = useRun();
  let input!: HTMLInputElement;
  const start = () => run(async () => {
    await props.host.startSession(input.value);
    input.value = '';
  });
  return (
    <>
      <p class="muted small">{t('session.none_open')}</p>
      <div class="ukd-row">
        <input
          class="text ukd-grow" maxlength={MAX_SESSION_NAME} placeholder={t('session.name_placeholder')} aria-label={t('session.name_placeholder')} autocomplete="off"
          ref={el => (input = el)}
          onKeyDown={event => {
            event.stopPropagation();
            // Not the Enter that ends a word in Japanese, Chinese or Korean
            if (event.key === 'Enter' && !event.isComposing) start();
          }}
        />
        <StartStop on={false} icon="play" start={t('session.start')} stop={t('session.end')} large={true} onClick={start} />
      </div>
    </>
  );
}

function Open(props: { session: SessionView; host: SessionsHost; openSummary: (sessionId: number) => void }) {
  const { t, tip } = usePage();
  const run = useRun();
  const end = () => run(async () => {
    const ended = await props.host.endSession();
    if (ended !== null) props.openSummary(ended);
  });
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
        <StartStop on={true} icon="play" stopIcon="stop" start={t('session.start')} stop={t('session.end')} tip={t('session.end_tip')} large={true} onClick={end} />
      </div>
    </>
  );
}

/** Kept with every letter, so nobody can forget to confirm a name before the song starts. */
function Singer(props: { singer: SingerSlot; host: SessionsHost }) {
  const { t } = usePage();
  const run = useRun();
  let input!: HTMLInputElement;
  createEffect(() => props.singer.name, name => {
    const shown = adopted(input.value, name);
    // Also the same text moves the cursor to the end
    if (shown !== input.value) input.value = shown;
  });
  const fallback = () => t('player.name', props.singer.playerId);
  return (
    <label class="ukd-row">
      <i class="ukd-dot" style={{ background: `var(--player-${props.singer.color})` }} />
      <input
        class="text ukd-grow" maxlength={MAX_SINGER_NAME} placeholder={fallback()} aria-label={fallback()} autocomplete="off" spellcheck={false} ref={el => (input = el)}
        onInput={event => {
          const name = event.currentTarget.value;
          run(() => props.host.setSingerName(props.singer.playerId, name));
        }}
        onKeyDown={event => event.stopPropagation()}
      />
    </label>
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
