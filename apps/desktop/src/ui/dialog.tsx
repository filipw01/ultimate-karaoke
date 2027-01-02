import type { JSX } from "@solidjs/web";
import { onSettled } from "solid-js";
import { tip } from "../app-state";
import { t } from "../texts";
import { Icon } from "./icon";

/**
 * A window in the window. The browser keeps the focus inside and gives it back; Escape and a click beside it close. `keep`: the
 * click does not, because something would be lost.
 */
export function Dialog(props: { class: string; title: string; keep?: boolean; close: () => void; children: JSX.Element }) {
  let dialog!: HTMLDialogElement;
  let title!: HTMLSpanElement;
  onSettled(() => {
    dialog.showModal();
    // Else the close button would have the focus, with its ring
    if (!dialog.querySelector("[autofocus]")) title.focus();
    return () => dialog.close();
  });
  return (
    <dialog
      ref={(el) => (dialog = el)}
      class={props.class}
      aria-label={props.title}
      onCancel={(event) => {
        event.preventDefault();
        props.close();
      }}
      onPointerDown={(event) => event.target === event.currentTarget && !props.keep && props.close()}
    >
      <div class="head">
        <span class="title ellipsis" tabindex={-1} ref={(el) => (title = el)}>{props.title}</span>
        <button type="button" class="icon-button" title={tip(t("details.close"))} onClick={() => props.close()}>
          <Icon name="close" />
        </button>
      </div>
      {props.children}
    </dialog>
  );
}
