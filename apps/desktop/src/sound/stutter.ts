/** The hint when the game could not be drawn evenly. */

import type { FrameCounts } from "@uk/game-view";
import { struggled } from "@uk/game-view";
import { listen } from "@tauri-apps/api/event";
import { say, openSettings, settings } from "../app-state";
import { t } from "../texts";

/** `GAME_FRAMES` in game/game.ts: it comes after a song. */
export const GAME_FRAMES = "game-frames";

let wasHinted = false;

export async function startStutter() {
  await listen<FrameCounts>(GAME_FRAMES, ({ payload }) => {
    if (!struggled(payload) || wasHinted || settings().reduceEffects) return;
    wasHinted = true;
    say("Info", () => t("effects_hint.title"), () => t("effects_hint.detail"), {
      ms: 10_000,
      buttons: [
        { label: t("effects_hint.open_settings"), act: () => openSettings("video") },
        { label: t("effects_hint.ignore"), act: () => {} },
      ],
    });
  });
}
