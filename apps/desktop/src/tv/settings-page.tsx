/**
 * Settings, from the hidden row, from the ⚙ between songs and from the pause screen. For now it opens today's panels; the
 * settings window of step S4 takes its place (docs/ui, rule 4).
 */
import { For } from "solid-js";
import { type PanelName, leaveSettings, panel, setShortcutsOpen, tip, togglePanel } from "../app-state";
import { sessions } from "../party/sessions";
import { isSinging } from "../party/state";
import { isSongbookOpen } from "../sound/songbook";
import { type TextKey, t } from "../texts";
import { Icon, type IconName } from "../ui/icon";

/** The keys are those of Ultrastar DJ; 5 was its displays, and the sessions have none. */
export const PANELS: { icon: IconName; label: TextKey; panel: PanelName; key?: number }[] = [
  { icon: "table", label: "panel.Layout", panel: "Layout", key: 1 },
  { icon: "songs", label: "panel.Sources", panel: "Sources", key: 2 },
  { icon: "speaker", label: "panel.AudioOutput", panel: "AudioOutput", key: 3 },
  { icon: "mic", label: "panel.AudioInput", panel: "AudioInput", key: 4 },
  { icon: "phone", label: "panel.Songbook", panel: "Songbook", key: 6 },
  { icon: "leaderboard", label: "panel.Sessions", panel: "Sessions" },
  { icon: "settings", label: "panel.Settings", panel: "Settings", key: 7 },
];

const LIVE_TIPS: Partial<Record<PanelName, TextKey>> = { Songbook: "window.songbook_active", Sessions: "window.session_running" };
const isLive = (name: PanelName) => (name === "Songbook" && isSongbookOpen()) || (name === "Sessions" && !!sessions()?.open);
/** Sound and microphones aren't changed under a song that is sung. */
export const isLocked = (name: PanelName | undefined) => isSinging() && (name === "AudioOutput" || name === "AudioInput");

export function SettingsPage() {
  return (
    <section class="settings-page" aria-label={t("tv.row_settings")}>
      <header>
        <button type="button" class="icon-button" data-do="leave-settings" aria-label={t("tv.back")} title={tip(t("tv.back"))} onClick={leaveSettings}>
          <Icon name="back" />
        </button>
        <h1>{t("tv.row_settings")}</h1>
      </header>
      <div class="settings-tiles">
        <For each={PANELS}>
          {(item) => (
            <button
              type="button"
              aria-label={t(item.label)}
              aria-expanded={panel() === item.panel ? "true" : "false"}
              class={{ live: isLive(item.panel) }}
              title={tip(isLive(item.panel) ? t(LIVE_TIPS[item.panel]!) : undefined)}
              disabled={isLocked(item.panel)}
              onClick={() => togglePanel(item.panel)}
            >
              <Icon name={item.icon} />
              <span>{t(item.label)}</span>
              {item.key ? <kbd>{item.key}</kbd> : null}
            </button>
          )}
        </For>
        <button type="button" aria-label={t("shortcuts.title")} onClick={() => setShortcutsOpen(true)}>
          <Icon name="keyboard" />
          <span>{t("shortcuts.title")}</span>
          <kbd>?</kbd>
        </button>
      </div>
    </section>
  );
}
