import { GameDisplays, TITLES } from "@uk/dj-panels";
import { Show } from "solid-js";
import { changeSettings, page, settings } from "../app-state";
import type { DisplaysView_Serialize } from "../bindings";
import { displays, displaysHost } from "../displays/state";
import { audio } from "../sound/audio";
import { stuttered } from "../sound/stutter";
import { t } from "../texts";
import { Panel } from "./panel";

export function DisplaysPanel() {
  const effects = () => ({
    stuttered: stuttered(), reduced: settings().reduceEffects, setReduced: (reduceEffects: boolean) => changeSettings({ reduceEffects }),
  });
  return (
    <Panel title={t(TITLES.gameDisplays)}>
      <Show when={displays()}>{(view) => <GameDisplays page={page} view={view() as DisplaysView_Serialize} players={audio()?.input.players ?? []} host={displaysHost} effects={effects()} />}</Show>
    </Panel>
  );
}
