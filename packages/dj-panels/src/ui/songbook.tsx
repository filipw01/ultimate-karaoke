import type { JSX } from '@solidjs/web';
import { Show, createEffect, createSignal, onSettled } from 'solid-js';
import { isOpenToAll, linkText, portOf, squareSize } from '../songbook.ts';
import type { SongbookHost, SongbookView } from '../songbook-host.ts';
import type { Page } from '../texts.ts';
import { PageContext, usePage, useRun } from './context.ts';
import { Dropdown, IconButton, StartStop, Switch } from './controls.tsx';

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

      <section class="card">
        <span>{t('songbook.guests_connect_via')}</span>
        {/* Another way would cut off the phones that are there */}
        <Dropdown
          name={t('songbook.guests_connect_via')} value={status().isPublic ? 'public' : 'wifi'} disabled={busy() || status().isRunning}
          options={[{ value: 'wifi', label: t('songbook.connect.Wi-Fi') }, { value: 'public', label: t('songbook.connect.Public link') }]}
          change={way => void slowly(() => props.host.setPublic(way === 'public'))}
        />
        <Show when={status().isRunning}><p class="muted small">{t('songbook.stop_to_change_connect')}</p></Show>
        <p class="muted small">{t(status().isPublic ? 'songbook.public_https_link_cloudflare' : 'songbook.only_phones_same_wi')}</p>
      </section>

      <Show when={status().isRunning}><Address view={props.view} /></Show>

      <section class="card">
        <Setting name={t('songbook.allow_requests')} about={t('songbook.off_guests_can_browse')} on={status().requestsOpen} change={on => run(() => props.host.setRequestsOpen(on))} />
        <Setting name={t('songbook.party_pin')} about={t('songbook.guests_must_enter_before')} on={status().pinEnabled} change={on => run(() => props.host.setPinEnabled(on))}>
          <Show when={isOpenToAll(status())}><p class="ukd-missing small">{t('songbook.no_pin_public_warning')}</p></Show>
        </Setting>
        <Show when={status().pinEnabled}>
          <div class="ukd-row">
            <strong class="ukd-pin ukd-grow">{status().pin}</strong>
            <IconButton icon="dice" name={t('songbook.new_pin')} onClick={() => run(() => props.host.regeneratePin())} />
          </div>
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

function Setting(props: { name: string; about?: string; on: boolean; change: (on: boolean) => void; children?: JSX.Element }) {
  return (
    <div class="setting">
      <div>
        <p>{props.name}</p>
        <Show when={props.about}><p class="muted small">{props.about}</p></Show>
        {props.children}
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

function Address(props: { view: SongbookView }) {
  const { t } = usePage();
  const link = () => props.view.status.link;
  const url = () => {
    const now = link();
    return now.state === 'open' ? now.url : '';
  };
  return (
    <section class="card">
      <span class="label">{t('songbook.address')}</span>
      <Show when={!props.view.status.isPublic}>
        <p class="ukd-address">{props.view.urls.join('\n')}</p>
        <p class="muted small">{t('songbook.several_addresses_several_network')}</p>
      </Show>
      <Show when={props.view.qr}>{qr => <QrCode qr={qr()} name={url() || props.view.urls.join(', ')} />}</Show>
      <Show when={url()}><p class="ukd-address small">{url()}</p></Show>
      <Show when={linkText(t, link())}>
        {text => <p class={['small', link().state === 'failed' ? 'ukd-missing' : 'muted']} role="status">{text()}</p>}
      </Show>
    </section>
  );
}

const CODE_SIZE = 180;

/** Black on white in both looks. One pixel per square, made larger by a whole number of the screen's pixels. */
function QrCode(props: { qr: readonly (readonly boolean[])[]; name: string }) {
  let canvas!: HTMLCanvasElement;
  const [pixelRatio, setPixelRatio] = createSignal(devicePixelRatio);
  onSettled(() => {
    // Also when the window comes to another screen
    const look = () => setPixelRatio(devicePixelRatio);
    window.addEventListener('resize', look);
    return () => window.removeEventListener('resize', look);
  });
  createEffect(() => props.qr, qr => {
    canvas.width = canvas.height = qr.length;
    const ctx = canvas.getContext('2d')!;
    ctx.fillStyle = '#fff';
    ctx.fillRect(0, 0, qr.length, qr.length);
    ctx.fillStyle = '#000';
    qr.forEach((row, y) => row.forEach((isDark, x) => isDark && ctx.fillRect(x, y, 1, 1)));
  });
  const side = () => `${squareSize(props.qr.length, CODE_SIZE, pixelRatio()) * props.qr.length}px`;
  return <canvas class="ukd-qr" role="img" aria-label={props.name} ref={el => (canvas = el)} style={{ width: side(), height: side() }} />;
}
