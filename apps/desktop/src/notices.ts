/** What the core has to tell the host, with a button where something can be done about it. */

import { panel, say, setPanel } from "./app-state";
import { events } from "./bindings";
import { isSinging } from "./party/state";
import { t } from "./texts";

/** The microphones aren't changed under a song that is sung. */
const toAudioInput = () =>
  panel() === "AudioInput" || isSinging() ? [] : [{ label: t("audio_input.calibrate"), act: () => void (isSinging() || setPanel("AudioInput")) }];

export async function startNotices() {
  await events.notice.listen(({ payload }) => say(payload.kind, payload.title, payload.detail, { duringSong: payload.duringSong }));
  await events.notCalibrated.listen(({ payload }) => say("Warning", payload.title, payload.detail, { buttons: toAudioInput() }));
}
