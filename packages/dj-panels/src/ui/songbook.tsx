import { Show, createEffect, createSignal } from 'solid-js';
import { portOf } from '../songbook.ts';
import type { SongbookHost, SongbookView } from '../songbook-host.ts';
import type { Page } from '../texts.ts';
import { PageContext, usePage, useRun } from './context.ts';
import { IconButton, StartStop, Switch } from './controls.tsx';
import { QrCode } from './qr-code.tsx';

export interface SongbookProps {
  readonly page: Page;
  readonly view: SongbookView;
  readonly host: SongbookHost;
}

/** The guests' songbook: on or off, how their phones get to it, and what they may do there. */
export function Songbook(props: SongbookProps) {
  return (
    <PageContext value={props.page}>
      <Panel {...props} />
    </PageContext>
  );
}

function Panel(props: SongbookProps) {
  const { t, failed } = usePage();
  const run = useRun();
  const status = () => props.view.status;
  /** It starts or stops, which takes a moment. */
  const [busy, setBusy] = createSignal(false);
  const slowly = async (command: () => Promise<void>) => {
    setBusy(true);
    try {
      await command();
    } catch (error) {
      failed(error);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div class="ukd-panel">
      <div class="ukd-actions">
        <StartStop
          on={status().isRunning} icon="play" stopIcon="stop" start={t('songbook.start')} stop={t('songbook.stop')} disabled={busy()} large={true}
          onClick={() => void slowly(() => (status().isRunning ? props.host.stop() : props.host.start()))}
        />
      </div>
      <Show when={!status().isRunning && status().error}>
        {error => <p class="ukd-missing small" role="alert">{t('songbook.could_not_start')}: {error()}</p>}
      </Show>
      <p class="muted small">{t('songbook.guests_scan_qr_code')}</p>
      <p class="muted small">{t('songbook.only_phones_same_wi')}</p>

      <Show when={status().isRunning}><Address view={props.view} host={props.host} /></Show>

      <section class="card">
        <Setting name={t('songbook.allow_requests')} about={t('songbook.off_guests_can_browse')} on={status().requestsOpen} change={on => run(() => props.host.setRequestsOpen(on))} />
        <Setting name={t('songbook.party_pin')} about={t('songbook.guests_must_enter_before')} on={status().pinEnabled} change={on => run(() => props.host.setPinEnabled(on))} />
        <p class="muted small">{t('songbook.dj_page_needs_pin')}</p>
        <Show when={status().pinEnabled}>
          <div class="ukd-row">
            <strong class="ukd-pin ukd-grow">{status().pin}</strong>
            <IconButton icon="dice" name={t('songbook.new_pin')} onClick={() => run(() => props.host.regeneratePin())} />
          </div>
          {/* No code for it: the one above is for guests */}
          <Show when={status().isRunning}>
            <div>
              <p class="muted small">{t('songbook.dj_page_address')}</p>
              <p class="ukd-address small">{props.view.urls.map(url => `${url}/dj`).join('\n')}</p>
            </div>
          </Show>
        </Show>
      </section>

      <section class="card">
        <Setting name={t('songbook.start_app')} on={status().autoStart} change={on => run(() => props.host.setAutoStart(on))} />
        <label class="setting">
          <span>
            {t('songbook.port')}
            <span class="muted small ukd-about">{t('songbook.applies_next_start')}</span>
          </span>
          <Port port={status().port} disabled={status().isRunning} change={port => run(() => props.host.setPort(port))} />
        </label>
      </section>
    </div>
  );
}

function Setting(props: { name: string; about?: string; on: boolean; change: (on: boolean) => void }) {
  return (
    <div class="setting">
      <div>
        <p>{props.name}</p>
        <Show when={props.about}><p class="muted small">{props.about}</p></Show>
      </div>
      <Switch on={props.on} name={props.name} change={on => props.change(on)} />
    </div>
  );
}

/** Sent when it is finished, not with every digit. What is no port is put back. */
function Port(props: { port: number; disabled: boolean; change: (port: number) => void }) {
  let input!: HTMLInputElement;
  createEffect(() => props.port, port => void (input.value = String(port)));
  return (
    <input
      class="text ukd-port" inputmode="numeric" autocomplete="off" spellcheck={false} disabled={props.disabled} ref={el => (input = el)}
      onChange={event => {
        const port = portOf(event.currentTarget.value);
        if (port === null) event.currentTarget.value = String(props.port);
        else if (port !== props.port) props.change(port);
      }}
      onKeyDown={event => {
        // The app's shortcuts are not meant
        event.stopPropagation();
        if (event.key === 'Enter') event.currentTarget.blur();
      }}
    />
  );
}

const CODE_SIZE = 180;

function Address(props: { view: SongbookView; host: SongbookHost }) {
  const { t } = usePage();
  const run = useRun();
  return (
    <section class="card">
      <span class="label">{t('songbook.address')}</span>
      <p class="ukd-address">{props.view.urls.join('\n')}</p>
      <p class="muted small">{t('songbook.several_addresses_several_network')}</p>
      <Show when={props.view.qr}>
        {qr => (
          <>
            {/* For guests to scan from across the room. The same click puts it away again. */}
            <button
              type="button" class="ukd-code" aria-describedby="ukd-code-hint" aria-pressed={props.view.isCodeFullScreen ? 'true' : 'false'}
              onClick={() => run(() => props.host.setCodeFullScreen(!props.view.isCodeFullScreen))}
            >
              <QrCode qr={qr()} name={props.view.urls.join(', ')} size={CODE_SIZE} />
            </button>
            <p class="muted small" id="ukd-code-hint">{t(props.view.isCodeFullScreen ? 'songbook.qr_hide_full_screen' : 'songbook.qr_show_full_screen')}</p>
          </>
        )}
      </Show>
    </section>
  );
}
