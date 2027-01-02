import { For, Show, createSignal } from "solid-js";
import { attempt } from "../app-state";
import { type SongFailed, events } from "../bindings";
import { t } from "../texts";
import { Dialog } from "../ui/dialog";
import { Icon } from "../ui/icon";

const [failure, setFailure] = createSignal<SongFailed | undefined>(undefined);

/** A song that did not load or broke off. The newest is shown until the host closes it. */
export const startFailures = () => events.songFailed.listen(({ payload }) => void setFailure(payload));

export function FailureOnWindow() {
  return (
    <Show when={failure()} keyed>
      {(failed) => (
        <Dialog class="ukc-dialog failure" title={failed.title} close={() => setFailure(undefined)}>
          <div class="body">
            <For each={failed.reasons}>{(reason) => <p>{reason}</p>}</For>
            <Show when={failed.details}>
              {(details) => (
                <details>
                  <summary class="muted small">{t("window.show_details")}</summary>
                  <pre>{details()}</pre>
                  <button type="button" class="button" onClick={() => void attempt(navigator.clipboard.writeText(details()))}>
                    <Icon name="copy" class="md" />
                    {t("window.copy_details")}
                  </button>
                </details>
              )}
            </Show>
          </div>
        </Dialog>
      )}
    </Show>
  );
}
