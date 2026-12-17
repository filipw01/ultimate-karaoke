import { AudioOutput, TITLES } from "@uk/dj-panels";
import { Show } from "solid-js";
import { page } from "../app-state";
import { audio, outputHost, noSound } from "../sound/audio";
import { t } from "../texts";
import { Panel } from "./panel";

export function AudioOutputPanel() {
  return (
    <Panel title={t(TITLES.audioOutput)}>
      <Show when={audio()} fallback={<p>{noSound()}</p>}>
        {(audio) => <AudioOutput page={page} view={audio().output} host={outputHost} />}
      </Show>
    </Panel>
  );
}
