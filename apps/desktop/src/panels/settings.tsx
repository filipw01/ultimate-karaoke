import { Show, createSignal, onSettled } from "solid-js";
import type { JSX } from "@solidjs/web";
import { attempt, changeSettings, chooseLanguage, info, say, setAboutOpen, settings, tip } from "../app-state";
import { type NoteBarStyle, commands } from "../bindings";
import { quit } from "../creator/editor";
import { setImportOpen } from "../creator/old-projects";
import { CreatorSettings } from "../creator/panels";
import { language, t } from "../texts";
import { Dropdown, Toggle } from "../ui/controls";
import { Panel } from "./panel";
import { YouTube } from "./youtube";

/** A name, what it is about, and what is set. */
function Setting(props: { name: string; about?: string; children: JSX.Element }) {
  return (
    <div class="setting">
      <div>
        {props.name}
        <Show when={props.about}><p class="muted small">{props.about}</p></Show>
      </div>
      {props.children}
    </div>
  );
}

export function SettingsPanel() {
  const languages = () => info()?.languages.map(({ code, name }) => ({ value: code, label: name })) ?? [];
  const themes = () => [
    { value: "dark", label: t("theme.Dark") },
    { value: "light", label: t("theme.Light") },
  ];
  return (
    <Panel title={t("panel.Settings")}>
      <section class="card">
        <Setting name={t("settings.language")}>
          <Dropdown width="180px" options={languages()} value={language()} change={(code) => void chooseLanguage(code)} />
        </Setting>
      </section>
      <section class="card">
        <Setting name={t("settings.theme")} about={t("settings.dark_easier_eyes_dim")}>
          <Dropdown
            width="180px"
            options={themes()}
            value={settings().lightTheme ? "light" : "dark"}
            change={(theme) => void changeSettings({ lightTheme: theme === "light" })}
          />
        </Setting>
      </section>
      <section class="card">
        <Setting name={t("settings.show_tooltips")} about={t("settings.explanations_when_hovering_buttons")}>
          <Toggle label={t("settings.show_tooltips")} on={settings().tooltips} change={(tooltips) => void changeSettings({ tooltips })} />
        </Setting>
      </section>
      <Game />
      <YouTube />
      <Backup />
      <CreatorSettings />
      <Logs />
      <button type="button" class="about-button muted small" data-do="about" title={tip(t("about.title"))} onClick={() => setAboutOpen(true)}>
        Ultimate Karaoke {info()?.version}
      </button>
    </Panel>
  );
}

/** How the displays look once there are some. */
function Game() {
  const styles = () => (["White", "Black"] as const).map((value) => ({ value, label: t(`note_bar.${value}`) }));
  return (
    <section class="card">
      <Setting name={t("settings.note_bar_style")} about={t("settings.background_note_bars_displays")}>
        <Dropdown width="120px" options={styles()} value={settings().noteBarStyle} change={(style) => void changeSettings({ noteBarStyle: style as NoteBarStyle })} />
      </Setting>
      <Setting name={t("settings.grid_lines")} about={t("settings.faint_lines_behind_notes")}>
        <Toggle label={t("settings.grid_lines")} on={settings().gridLines} change={(gridLines) => void changeSettings({ gridLines })} />
      </Setting>
      <Setting name={t("settings.reduce_effects")} about={t("settings.reduce_effects_hint")}>
        <Toggle label={t("settings.reduce_effects")} on={settings().reduceEffects} change={(reduceEffects) => void changeSettings({ reduceEffects })} />
      </Setting>
    </section>
  );
}

function Backup() {
  // They take the place of the present ones at the next start
  const [waiting, setWaiting] = createSignal(false);
  const backUp = async () => {
    const backup = await attempt(commands.backUp(t("settings.backup_title")));
    if (backup) say("Success", t("settings.backup_saved", backup.documents, backup.file));
  };
  const restore = async () => (await attempt(commands.restore(t("settings.restore_title")))) && setWaiting(true);
  const takeOver = async () => (await attempt(commands.takeOverUltrastarDj().then(() => true))) && setWaiting(true);
  return (
    <section class="card">
      <span>{t("settings.backup")}</span>
      <p class="muted small">{t("settings.settings_players_mics_outputs")}</p>
      <div class="row-of-buttons">
        <button type="button" class="button" title={t("settings.save_your_settings_song")} onClick={() => void backUp()}>{t("settings.back_up")}</button>
        <button type="button" class="button" title={t("settings.pick_backup_zip_replaces")} onClick={() => void restore()}>{t("settings.restore")}</button>
      </div>
      <Show when={info()?.has_ultrastar_dj}>
        <Setting name="Ultrastar DJ" about={t("party.take_over_about")}>
          <button type="button" class="button" data-do="take-over" onClick={() => void takeOver()}>{t("party.take_over")}</button>
        </Setting>
      </Show>
      <Setting name="Ultrastar Creator Tool" about={t("import.about")}>
        <button type="button" class="button" data-do="import-projects" onClick={() => setImportOpen(true)}>{t("import.open")}</button>
      </Setting>
      <Show when={waiting()}>
        <Setting name={t("party.restart_needed")}>
          <button type="button" class="button go" onClick={() => void quit()}>{t("settings.quit_now")}</button>
        </Setting>
      </Show>
    </section>
  );
}

function Logs() {
  const [crashes, setCrashes] = createSignal(0);
  onSettled(() => void attempt(commands.countCrashReports()).then((count) => setCrashes(count ?? 0)));
  return (
    <section class="card">
      <span>{t("settings.logs_data")}</span>
      <p class="muted small">{t("settings.log_records_what_app")}</p>
      <div class="row-of-buttons wrap">
        <button type="button" class="button" onClick={() => void attempt(commands.openTodaysLog())}>{t("settings.today_s_log")}</button>
        <button type="button" class="button" onClick={() => void attempt(commands.openLogFolder())}>{t("settings.log_folder")}</button>
        <button type="button" class="button" title={t("settings.settings_song_library_cache")} onClick={() => void attempt(commands.openDataFolder())}>
          {t("settings.app_data")}
        </button>
        <Show when={crashes()}>
          {(count) => (
            <button type="button" class="button" title={t("settings.macos_wrote_these_when")} onClick={() => void attempt(commands.showNewestCrashReport())}>
              {count() === 1 ? t("settings.crash_report_one") : t("settings.crash_reports", count())}
            </button>
          )}
        </Show>
      </div>
      <p class="muted small">{t("app.log_contents")}</p>
    </section>
  );
}
