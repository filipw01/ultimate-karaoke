import { listen } from "@tauri-apps/api/event";
/** What the core has to tell the host, with a button where something can be done about it. */

import { fromSaid, openSettings, say, view } from "./app-state";
import { events } from "./bindings";
import { isSinging } from "./party/state";
import { t } from "./texts";

/** The microphones aren't changed under a song that is sung. */
const toAudioInput = () =>
  view() === "settings" || isSinging()
    ? []
    : [{ label: t("audio_input.calibrate"), act: () => void (isSinging() || openSettings("microphones")) }];

export async function startNotices() {
  await listen<boolean>("network-status", ({ payload: online }) => {
    const [title, detail] = online
      ? (["net.back_online", "net.back_online_detail"] as const)
      : (["net.offline", "net.offline_detail"] as const);
    say(online ? "Success" : "Warning", () => t(title), () => t(detail));
  });
  await events.notice.listen(({ payload }) =>
    say(payload.kind, fromSaid(payload.title), fromSaid(payload.detail), {
      duringSong: payload.duringSong,
      ...(payload.title.key === "mic.connected" && !isSinging() && view() !== "settings"
        ? { buttons: [{ label: t("settings.page.microphones"), act: () => void (isSinging() || openSettings("microphones")) }] }
        : {}),
    }),
  );
  await events.notCalibrated.listen(({ payload }) => say("Warning", fromSaid(payload.title), fromSaid(payload.detail), { buttons: toAudioInput() }));
}
