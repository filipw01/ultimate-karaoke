/** What is downloaded, one line for each: how far it is, its size and its licence. The editor's question and the app's own pages show the same. */
import { For, Show } from 'solid-js';
import type { TextKey } from '../texts.ts';
import { Icon } from './icon.tsx';
import type { IconName } from './icon.tsx';

/** `waiting`: somebody said yes, and another one comes first. Left out: nobody has said yes yet. */
export type DownloadState = 'there' | 'coming' | 'waiting' | 'failed';

export interface DownloadRow {
  readonly id: string;
  readonly name: string;
  /** What it does, in a few words. */
  readonly about?: string | undefined;
  /** How big it is, or another short word in that place. */
  readonly size: string;
  readonly licence: string;
  readonly nonCommercial: boolean;
  readonly state?: DownloadState | undefined;
  /** Of one that is coming. */
  readonly percent?: number | undefined;
  /** Why it did not come. */
  readonly error?: string | undefined;
}

const ICONS: Readonly<Record<DownloadState, IconName>> = { there: 'saved', coming: 'download', waiting: 'waiting', failed: 'error' };

/** `data-download` is the download's id, `data-state` its state. */
export function DownloadRows(props: { rows: readonly DownloadRow[]; t: (key: Extract<TextKey, `editor.download_${string}`>, ...args: string[]) => string }) {
  return (
    <ul class="uke-parts">
      <For each={props.rows} keyed={row => row.id}>
        {row => (
          <li class="uke-part" data-download={row().id} data-state={row().state}>
            <span class="uke-part-state"><Icon name={row().state ? ICONS[row().state!] : 'download'} class="md" /></span>
            <div class="uke-part-about">
              <b>{row().name}</b>
              <span class="small muted">
                <Show when={row().about}>{about => <>{about()} · </>}</Show>
                {props.t('editor.download_licence', row().licence)}
              </span>
              <Show when={row().nonCommercial}><span class="uke-part-limit small">{props.t('editor.download_non_commercial')}</span></Show>
              <Show when={row().state === 'failed' && row().error}>{error => <span class="small uke-danger" role="alert">{error()}</span>}</Show>
              <Show when={row().state === 'coming'}>
                <span
                  class="uke-progress" role="progressbar" aria-label={row().name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(row().percent ?? 0)}
                >
                  <span style={{ width: `${row().percent ?? 0}%` }} />
                </span>
              </Show>
            </div>
            <span class="uke-part-size small muted">{row().state === 'coming' ? `${Math.round(row().percent ?? 0)} % · ${row().size}` : row().size}</span>
          </li>
        )}
      </For>
    </ul>
  );
}
