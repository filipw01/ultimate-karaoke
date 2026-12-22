/**
 * The row "Sing · Songs · Workshop · Settings" (docs/ui, rule 1): hidden until Tab is pressed or the small ☰ in the corner
 * is clicked. After them what an evening leaves: its singing sessions, and ending it (rule 19). Choosing closes it, Esc and a click elsewhere too.
 * Tab goes on from its end to the controls at the foot of the page, and from their end back to it.
 */
import { For, Show, createEffect, onSettled } from "solid-js";
import { type View, rowOpen, setPanel, setRowOpen, setView, tip, view } from "../app-state";
import { leaveWorkshop } from "../creator/editor";
import { askEnd, sessions } from "../party/sessions";
import { gameLayer } from "../game/state";
import { type TextKey, t } from "../texts";
import { Icon } from "../ui/icon";

const VIEWS: { view: View; label: TextKey }[] = [
  { view: "sing", label: "tv.row_sing" },
  { view: "songs", label: "tv.row_songs" },
  { view: "workshop", label: "tv.row_workshop" },
  { view: "settings", label: "tv.row_settings" },
];

/** From the Workshop the editor saves first where it has to. */
export const go = (to: View) => {
  setRowOpen(false);
  if (view() === "workshop") void leaveWorkshop(to);
  else setView(to);
};

/** Never while the game is in front: it has its own keys. */
const hidden = () => !!gameLayer()?.isUp;

/** The controls at the foot of the TV and of the Songs page, as far as they can be used now. */
const foot = () =>
  [...document.querySelectorAll<HTMLElement>(".tv-foot button:enabled, .uks-songs:not(.workshop) > .book > footer button:enabled")].filter((button) => button.offsetParent);

/** From one of them to the next or the one before. False: the focus is not there, or at their end. */
export function alongFoot(by: 1 | -1) {
  const buttons = foot();
  const at = buttons.indexOf(document.activeElement as HTMLElement);
  const next = at < 0 ? undefined : buttons[at + by];
  next?.focus();
  return !!next;
}

export function Row() {
  let row!: HTMLElement;
  createEffect(
    () => rowOpen() && !hidden(),
    (open) => {
      if (!open) return;
      // Its own choice has the focus, so arrows and Enter work at once
      queueMicrotask(() => row?.querySelector<HTMLElement>('[aria-current="page"]')?.focus());
    },
  );
  onSettled(() => {
    const outside = (event: PointerEvent) => {
      const target = event.target as Element;
      if (rowOpen() && !row?.contains(target) && !target.closest(".row-button")) setRowOpen(false);
    };
    window.addEventListener("pointerdown", outside);
    return () => window.removeEventListener("pointerdown", outside);
  });
  const step = (event: KeyboardEvent) => {
    const buttons = [...row.querySelectorAll<HTMLElement>("button")];
    const at = buttons.indexOf(document.activeElement as HTMLElement);
    const by = event.key === "ArrowRight" || (event.key === "Tab" && !event.shiftKey) ? 1 : event.key === "ArrowLeft" || event.key === "Tab" ? -1 : 0;
    if (by) {
      event.preventDefault();
      event.stopPropagation();
      const after = event.key === "Tab" && !buttons[at + by] && foot().at(by > 0 ? 0 : -1);
      if (after) {
        after.focus();
        setRowOpen(false);
        return;
      }
      buttons[(at + by + buttons.length) % buttons.length]?.focus();
    } else if (event.key === "Enter") {
      // Also when the key does not come from a keyboard
      event.preventDefault();
      event.stopPropagation();
      (document.activeElement as HTMLElement | null)?.click();
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      setRowOpen(false);
    }
  };
  return (
    <>
      <Show when={!hidden()}>
        <button
          type="button" class="row-button" aria-label={t("tv.row_open")} title={tip(t("tv.row_open"))} aria-expanded={rowOpen() ? "true" : "false"}
          onClick={() => setRowOpen(!rowOpen())}
        >
          <Icon name="menu" />
        </button>
      </Show>
      <Show when={rowOpen() && !hidden()}>
        <nav class="view-row" ref={(element) => (row = element)} onKeyDown={step}>
          <For each={VIEWS}>
            {(item) => (
              <button type="button" data-view={item.view} aria-current={view() === item.view ? "page" : undefined} onClick={() => go(item.view)}>
                {t(item.label)}
              </button>
            )}
          </For>
          <i class="view-row-line" aria-hidden="true" />
          <button type="button" data-do="sessions" onClick={() => (setRowOpen(false), setPanel("Sessions"))}>{t("panel.Sessions")}</button>
          <Show when={sessions()?.open}>
            <button type="button" data-do="end-evening" onClick={() => (setRowOpen(false), askEnd(true))}>{t("session.end")}</button>
          </Show>
        </nav>
      </Show>
    </>
  );
}
