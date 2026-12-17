import { AudioInput, TITLES } from "@uk/dj-panels";
import { Show } from "solid-js";
import { page } from "../app-state";
import { audio, inputHost, noSound } from "../sound/audio";
import { t } from "../texts";
import { Panel } from "./panel";

export function AudioInputPanel() {
  return (
    <Panel title={t(TITLES.audioInput)}>
      <Show when={audio()} fallback={<p>{noSound()}</p>}>
        {(audio) => <AudioInput page={page} view={audio()} host={inputHost} />}
      </Show>
    </Panel>
  );
}
