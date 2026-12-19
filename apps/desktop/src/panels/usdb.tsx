import { Show } from "solid-js";
import { openSettings, tip } from "../app-state";
import { usdb } from "../party/state";
import { t } from "../texts";

export function timeLeft(minutes: number): string {
  return minutes < 90 ? t("time.minutes", Math.max(1, Math.round(minutes))) : t("time.hours", minutes / 60);
}

export function TextsProgress() {
  const texts = () => usdb()?.texts;
  const shown = () => texts() && usdb()!.hasLogin && texts()!.target > 0 && !texts()!.complete;
  const suffix = () =>
    texts()!.paused ? t("library.texts_paused_suffix") : texts()!.active ? "" : t("library.texts_waiting_suffix");
  const about = () => {
    if (texts()!.paused) return t("library.texts_tip_paused");
    return texts()!.active ? t("library.texts_tip_active", timeLeft(texts()!.minutesLeft)) : t("library.texts_tip_waiting");
  };
  return (
    <Show when={shown()}>
      <button type="button" class="muted" title={tip(about())} onClick={() => openSettings("online")}>
        {t("library.texts_progress", texts()!.percent, texts()!.done, texts()!.target)}
        {suffix()}
      </button>
    </Show>
  );
}
