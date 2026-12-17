import { For, Show } from "solid-js";
import { dismiss, toasts } from "../app-state";
import { t } from "../texts";
import { Icon } from "./icon";

export function Toasts() {
  return (
    <div class="toasts" role="status">
      <For each={toasts()} keyed={(toast) => toast.id}>
        {(toast) => (
          <div class={["toast", toast().kind]}>
            <Icon name={toast().kind === "Warning" ? "warning" : toast().kind === "Success" ? "checkCircle" : "info"} />
            <div>
              {toast().title}
              <Show when={toast().detail}>
                <p class="muted">{toast().detail}</p>
              </Show>
              <Show when={toast().buttons.length}>
                <div class="row-of-buttons wrap">
                  <For each={toast().buttons} keyed={(button) => button.label}>
                    {(button) => (
                      <button type="button" class="button" onClick={() => (dismiss(toast().id), button().act())}>{button().label}</button>
                    )}
                  </For>
                </div>
              </Show>
            </div>
            <button type="button" class="icon-button" aria-label={t("window.dismiss")} onClick={() => dismiss(toast().id)}>
              <Icon name="close" class="md" />
            </button>
          </div>
        )}
      </For>
    </div>
  );
}
