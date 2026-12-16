import { changeSettings, chooseLanguage, info, settings } from "../app-state";
import { language, t } from "../texts";
import { Dropdown, Toggle } from "../ui/controls";
import { Panel } from "./panel";

export function SettingsPanel() {
  const languages = () => info()?.languages.map(({ code, name }) => ({ value: code, label: name })) ?? [];
  const themes = () => [
    { value: "dark", label: t("theme.Dark") },
    { value: "light", label: t("theme.Light") },
  ];
  return (
    <Panel title={t("panel.Settings")}>
      <section class="card">
        <div class="setting">
          {t("settings.language")}
          <Dropdown width="180px" options={languages()} value={language()} change={(code) => void chooseLanguage(code)} />
        </div>
      </section>
      <section class="card">
        <div class="setting">
          <div>
            {t("settings.theme")}
            <p class="muted small">{t("settings.dark_easier_eyes_dim")}</p>
          </div>
          <Dropdown
            width="180px"
            options={themes()}
            value={settings().lightTheme ? "light" : "dark"}
            change={(theme) => void changeSettings({ lightTheme: theme === "light" })}
          />
        </div>
      </section>
      <section class="card">
        <div class="setting">
          <div>
            {t("settings.show_tooltips")}
            <p class="muted small">{t("settings.explanations_when_hovering_buttons")}</p>
          </div>
          <Toggle label={t("settings.show_tooltips")} on={settings().tooltips} change={(tooltips) => void changeSettings({ tooltips })} />
        </div>
      </section>
      <p class="muted small">Ultimate Karaoke {info()?.version}</p>
    </Panel>
  );
}
