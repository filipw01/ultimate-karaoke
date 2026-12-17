/** Whether the displays could draw the last song evenly, and the hint when they could not. */

import type { FrameCounts } from "@uk/game-view";
import { struggled } from "@uk/game-view";
import { listen } from "@tauri-apps/api/event";
import { createEffect, createRoot, createSignal } from "solid-js";
import { say, setPanel, settings } from "../app-state";
import { isSinging } from "../party/state";
import { t } from "../texts";

/** `DISPLAY_FRAMES` in displays/game.ts: every display sends it after a song. */
export const DISPLAY_FRAMES = "display-frames";

const [stuttered, setStuttered] = createSignal(false);
export { stuttered };
let isOfNewSong = true;
let wasHinted = false;

export async function startStutter() {
  createRoot(() => createEffect(isSinging, (singing) => void (singing && (isOfNewSong = true))));
  await listen<FrameCounts>(DISPLAY_FRAMES, ({ payload }) => {
    const did = struggled(payload);
    // One of two displays is enough
    setStuttered((before) => did || (before && !isOfNewSong));
    isOfNewSong = false;
    if (!did || wasHinted || settings().reduceEffects) return;
    wasHinted = true;
    say("Info", t("effects_hint.title"), t("effects_hint.detail"), {
      ms: 10_000,
      buttons: [
        { label: t("effects_hint.open_settings"), act: () => setPanel("Settings") },
        { label: t("effects_hint.ignore"), act: () => {} },
      ],
    });
  });
}
