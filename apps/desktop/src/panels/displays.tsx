import { GameDisplays, TITLES } from "@uk/dj-panels";
import { Show } from "solid-js";
import { page } from "../app-state";
import type { DisplaysView_Serialize } from "../bindings";
import { displays, displaysHost } from "../displays/state";
import { audio } from "../sound/audio";
import { t } from "../texts";
import { Panel } from "./panel";

export function DisplaysPanel() {
  return (
    <Panel title={t(TITLES.gameDisplays)}>
      <Show when={displays()}>{(view) => <GameDisplays page={page} view={view() as DisplaysView_Serialize} players={audio()?.input.players ?? []} host={displaysHost} />}</Show>
    </Panel>
  );
}
