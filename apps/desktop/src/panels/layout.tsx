import { For } from "solid-js";
import { changeSettings, settings, tip } from "../app-state";
import { OPTIONAL_COLUMNS, toggled } from "../library/columns";
import { showMarked } from "../library/state";
import { t } from "../texts";
import { Toggle } from "../ui/controls";
import { Panel } from "./panel";

export function LayoutPanel() {
  return (
    <Panel title={t("panel.Layout")}>
      <section class="card">
        <span class="label">{t("layout.library_columns")}</span>
        <For each={OPTIONAL_COLUMNS}>
          {(column) => (
            <div class="setting">
              {t(`column_name.${column}`)}
              <Toggle
                label={t(`column_name.${column}`)}
                on={settings().columns.includes(column)}
                change={() => void changeSettings({ columns: toggled(settings().columns, column) })}
              />
            </div>
          )}
        </For>
        <p class="muted small">{t("layout.title_always_shown_when")}</p>
      </section>
      <section class="card">
        <div class="setting">
          <div>
            {t("layout.show_broken_songs")}
            <p class="muted small">{t("layout.songs_you_marked_broken")}</p>
          </div>
          <Toggle
            label={t("layout.show_broken_songs")}
            on={settings().showBroken}
            change={(showBroken) => void showMarked({ showBroken }, changeSettings)}
          />
        </div>
      </section>
      <section class="card">
        <div class="setting">
          <div>
            {t("layout.show_blacklisted_songs")}
            <p class="muted small">{t("layout.songs_you_blacklisted")}</p>
          </div>
          <Toggle
            label={t("layout.show_blacklisted_songs")}
            on={settings().showBlacklisted}
            tip={tip(t("layout.show_blacklisted_tip"))}
            change={(showBlacklisted) => void showMarked({ showBlacklisted }, changeSettings)}
          />
        </div>
      </section>
    </Panel>
  );
}
