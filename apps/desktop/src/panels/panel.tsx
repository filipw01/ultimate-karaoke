import type { JSX } from "@solidjs/web";
import { onSettled } from "solid-js";
import { setPanel, tip } from "../app-state";
import { t } from "../texts";
import { Icon } from "../ui/icon";

/** A panel beside the settings' list. One at a time; it closes with ✕, Escape, its button, or a press outside. */
export function Panel(props: { title: string; children: JSX.Element }) {
  let box!: HTMLElement;
  onSettled(() => {
    // With the keyboard it is used at once: Tab goes on from here
    box.querySelector<HTMLElement>(".body button:enabled")?.focus({ preventScroll: true });
    const outside = (event: PointerEvent) => {
      const target = event.target as Element;
      // The settings' buttons open and close by themselves; a dialog from the panel is in front of it
      if (!box.contains(target) && !target.closest(".settings-tiles, dialog, .toasts")) setPanel(undefined);
    };
    window.addEventListener("pointerdown", outside);
    return () => window.removeEventListener("pointerdown", outside);
  });
  return (
    <section class="popover" aria-label={props.title} ref={(el) => (box = el)}>
      <div class="head">
        <span class="title ellipsis">{props.title}</span>
        <button type="button" class="icon-button" title={tip(t("window.close"))} onClick={() => setPanel(undefined)}>
          <Icon name="close" />
        </button>
      </div>
      <div class="body">{props.children}</div>
    </section>
  );
}
