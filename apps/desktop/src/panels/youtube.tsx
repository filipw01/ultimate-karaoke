import { Show, createSignal, onSettled } from "solid-js";
import { attempt, tip } from "../app-state";
import { type YtDlpState, commands, events } from "../bindings";
import { t } from "../texts";
import { Icon } from "../ui/icon";

/** YouTube songs need a current yt-dlp: YouTube changes often, yt-dlp follows within days. */
export function YouTube() {
  const [state, setState] = createSignal<YtDlpState | undefined>(undefined);
  onSettled(() => {
    const listening = events.ytDlpChanged.listen(({ payload }) => void setState(payload));
    void attempt(commands.ytDlp()).then((now) => now && setState((newer) => newer ?? now));
    return () => void listening.then((stop) => stop());
  });

  const note = (now: YtDlpState) => {
    if (now.note) return now.note;
    if (now.updateAvailable) return t("settings.ytdlp_newer", now.latest ?? "");
    return now.latest ? t("settings.ytdlp_up_to_date") : "";
  };
  return (
    <Show when={state()}>
      {(now) => (
        <section class="card youtube">
          <span>YouTube</span>
          <div class="setting">
            <div role="status">
              {now().version ? `yt-dlp ${now().version}` : t("settings.ytdlp_not_found")}
              <Show when={note(now())}><p class="muted small">{note(now())}</p></Show>
            </div>
            <button
              type="button"
              class="button"
              data-do="update-yt-dlp"
              title={tip(t("settings.downloads_newest_yt_dlp"))}
              disabled={now().isBusy}
              onClick={() => void attempt(commands.updateYtDlp())}
            >
              <Icon name="update" class="md" />
              {now().updateAvailable ? t("settings.ytdlp_update_to", now().latest ?? "") : t("settings.ytdlp_check")}
            </button>
          </div>
          <p class="muted small">{t("settings.yt_dlp_fetches_every")}</p>
        </section>
      )}
    </Show>
  );
}
