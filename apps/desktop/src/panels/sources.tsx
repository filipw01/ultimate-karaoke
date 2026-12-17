import { For, Show } from "solid-js";
import { attempt, tip } from "../app-state";
import { commands } from "../bindings";
import { scanning, sources } from "../library/state";
import { number, t } from "../texts";
import { Toggle } from "../ui/controls";
import { Icon } from "../ui/icon";
import { Panel } from "./panel";
import { UsdbCard } from "./usdb";

export const addFolder = () => attempt(commands.addSource(t("sources.add_folder_title")));

export function SourcesPanel() {
  const busy = () => scanning() !== undefined;
  return (
    <Panel title={t("panel.Sources")}>
      <For each={sources().filter((source) => source.path !== null)} keyed={(source) => source.id}>
        {(source) => (
          <section class="card source">
            <div class="setting">
              <strong class="ellipsis">{source().label}</strong>
              <Toggle
                label={source().label}
                on={source().enabled}
                tip={tip(t("sources.off_folder_s_songs"))}
                change={(enabled) => void attempt(commands.setSourceEnabled(source().id, enabled))}
              />
            </div>
            <div class="small muted path ellipsis" title={source().path ?? undefined}>
              <bdi>{source().path}</bdi>
            </div>
            <div class="setting">
              <span class="small muted">{t("sources.n_songs", number(source().songs))}</span>
              <span class="row-of-buttons">
                <button
                  type="button"
                  class="icon-button"
                  title={tip(t("app.show_in_folder"))}
                  onClick={() => void attempt(commands.openSourceFolder(source().id))}
                >
                  <Icon name="folder" class="md" />
                </button>
                <button
                  type="button"
                  class="icon-button"
                  disabled={busy() || !source().enabled}
                  title={tip(t("sources.rescan"))}
                  onClick={() => void attempt(commands.rescanSource(source().id))}
                >
                  <Icon name="refresh" class="md" />
                </button>
                <button
                  type="button"
                  class="icon-button"
                  disabled={busy()}
                  title={tip(t("sources.remove_source"))}
                  onClick={() => void attempt(commands.removeSource(source().id))}
                >
                  <Icon name="remove" class="md" />
                </button>
              </span>
            </div>
            <Show when={source().enabled && !source().available}>
              <p class="small bad">{t("sources.folder_not_found_drive")}</p>
            </Show>
          </section>
        )}
      </For>
      <Show when={scanning()}>{(scan) => <p class="small">{t("sources.scanning", scan().songs, scan().files)}</p>}</Show>
      <button type="button" class="button go" disabled={busy()} onClick={() => void addFolder()}>
        <Icon name="addFolder" class="md" />
        {t("sources.add_folder")}
      </button>
      <p class="muted small">{t("sources.folders_are_scanned_recursively")}</p>
      <UsdbCard />
    </Panel>
  );
}
