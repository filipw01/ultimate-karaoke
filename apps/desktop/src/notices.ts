/** What the core has to tell the host, with a button where something can be done about it. */

import { openSettings, say, view } from "./app-state";
import { events } from "./bindings";
import { isSinging } from "./party/state";
import { t } from "./texts";

/** The microphones aren't changed under a song that is sung. */
const toAudioInput = () =>
  view() === "settings" || isSinging()
    ? []
    : [{ label: t("audio_input.calibrate"), act: () => void (isSinging() || openSettings("microphones")) }];

export async function startNotices() {
  await events.notice.listen(({ payload }) =>
    say(payload.kind, payload.title, payload.detail, { duringSong: payload.duringSong }),
  );
  await events.notCalibrated.listen(({ payload }) => say("Warning", payload.title, payload.detail, { buttons: toAudioInput() }));
}
