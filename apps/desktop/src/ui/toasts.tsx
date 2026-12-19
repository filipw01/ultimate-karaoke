import { For, Show, createEffect, createMemo } from "solid-js";
import { type Toast, dismiss, toasts, words } from "../app-state";
import { gameLayer } from "../game/state";
import { card } from "../sound/player";
import { t } from "../texts";
import { Icon } from "./icon";

/** While a song runs only what changes the singing now is told, small and in a corner (docs/ui, rule 2). */
const songRuns = () =>
  card()?.state === "Countdown" || card()?.state === "Playing" || (card()?.state === "Score" && gameLayer()?.isUp);

/** The ones whose time runs: it begins when one is seen. */
const timed = new Set<number>();

export function Toasts() {
  const seen = createMemo((): readonly Toast[] => (songRuns() ? toasts().filter((toast) => toast.duringSong) : toasts()));
  createEffect(seen, (now) => {
    for (const { id, ms } of now) {
      if (timed.has(id)) continue;
      timed.add(id);
      // How long a message stays: not a time of the song
      setTimeout(() => (timed.delete(id), dismiss(id)), ms);
    }
  });
  return (
    <div class={["toasts", { "during-song": songRuns() }]} role="status">
      <For each={seen()} keyed={(toast) => toast.id}>
        {(toast) => (
          <div class={["toast", toast().kind]}>
            <Icon name={toast().kind === "Warning" ? "warning" : toast().kind === "Success" ? "checkCircle" : "info"} />
            <div>
              {words(toast().title)}
              <Show when={words(toast().detail)}>
                <p class="muted">{words(toast().detail)}</p>
              </Show>
              <Show when={toast().details}>
                <details class="toast-details">
                  <summary>{t("notice.details")}</summary>
                  <pre>{toast().details}</pre>
                </details>
              </Show>
              <Show when={toast().buttons.length && !songRuns()}>
                <div class="row-of-buttons wrap">
                  <For each={toast().buttons} keyed={(button) => button.label}>
                    {(button) => (
                      <button type="button" class="button" onClick={() => (dismiss(toast().id), button().act())}>
                        {button().label}
                      </button>
                    )}
                  </For>
                </div>
              </Show>
            </div>
            <Show when={!songRuns()}>
              <button type="button" class="icon-button" aria-label={t("window.dismiss")} onClick={() => dismiss(toast().id)}>
                <Icon name="close" class="md" />
              </button>
            </Show>
          </div>
        )}
      </For>
    </div>
  );
}
