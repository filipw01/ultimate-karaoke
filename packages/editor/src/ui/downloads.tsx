import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';
import { sizeText } from '../downloads.ts';
import type { Downloads, Offer } from '../downloads.ts';
import type { Translate } from '../texts.ts';
import { Icon } from './icon.tsx';

export interface DownloadDialogProps {
  readonly downloads: Downloads;
  readonly t: Translate;
  readonly language?: string | undefined;
}

/** Asks before a download and shows how far it is. It is only there while `downloads` has an offer, and needs nothing around it. */
export function DownloadDialog(props: DownloadDialogProps) {
  const [offer, setOffer] = createSignal<Offer | null>(null);
  onSettled(() => {
    const end = props.downloads.onOffer(() => setOffer(() => props.downloads.offer));
    setOffer(() => props.downloads.offer);
    return end;
  });
  return <Show when={offer()}>{shown => <Asked {...props} offer={shown()} />}</Show>;
}

function Asked(props: DownloadDialogProps & { offer: Offer }) {
  let dialog!: HTMLDialogElement;
  const t: Translate = (key, ...args) => props.t(key, ...args);
  const left = createMemo(() => props.offer.downloads.filter(({ id }) => !props.offer.there.has(id)));
  onSettled(() => {
    const before = document.activeElement;
    dialog.showModal();
    return () => {
      dialog.close();
      if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
    };
  });
  return (
    <dialog
      ref={el => (dialog = el)} class="uke-dialog uke-downloads" aria-label={t('editor.download_title')}
      onCancel={event => {
        event.preventDefault();
        props.downloads.decline();
      }}
      // Not for the editor or a window below
      onKeyDown={event => event.stopPropagation()}
    >
      <div class="head"><span class="title">{t('editor.download_title')}</span></div>
      <div class="uke-dialog-body">
        <p class="small muted">{t('editor.download_about')}</p>
        <ul class="uke-parts">
          <For each={props.offer.downloads} keyed={part => part.id}>
            {part => (
              <li>
                <div class="uke-part">
                  <span>{part().name}</span>
                  <span class="small muted">{sizeText([part()], props.language)}</span>
                  <Show when={props.offer.there.has(part().id)}><Icon name="saved" class="sm uke-has" /></Show>
                </div>
                <div class="small muted">
                  {t('editor.download_licence', part().licence)}
                  <Show when={part().non_commercial}> · <b>{t('editor.download_non_commercial')}</b></Show>
                </div>
                <Show when={props.offer.now?.id === part().id && props.offer.now}>
                  {now => (
                    <div class="uke-part small" role="progressbar" aria-label={part().name} aria-valuemin="0" aria-valuemax="100" aria-valuenow={now().percent}>
                      <span class="uke-progress"><span style={{ width: `${now().percent}%` }} /></span>
                      <span>{Math.round(now().percent)} %</span>
                    </div>
                  )}
                </Show>
              </li>
            )}
          </For>
        </ul>
        <Show when={props.offer.error}>{error => <p class="small uke-danger" role="alert">{error()}</p>}</Show>
        <div class="uke-actions">
          <button type="button" class="button plain" onClick={() => props.downloads.decline()}>{t('editor.cancel')}</button>
          <button type="button" class="button go" disabled={!!props.offer.now} onClick={() => props.downloads.accept()}>
            {props.offer.now ? t('editor.download_running') : t('editor.download_accept', sizeText(left(), props.language))}
          </button>
        </div>
      </div>
    </dialog>
  );
}
