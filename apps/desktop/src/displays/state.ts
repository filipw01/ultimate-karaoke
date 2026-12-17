/** The singers' displays, as the core has them, and what the Game Displays panel can do. */
import { createSignal, flush } from "solid-js";
import type { DisplaysHost } from "@uk/dj-panels";
import { type DisplaysView, commands, events } from "../bindings";

const [displays, setDisplays] = createSignal<DisplaysView | undefined>(undefined);
export { displays };

export async function startDisplays() {
  await events.displaysChanged.listen(({ payload }) => show(payload));
  show(await commands.displays());
}

function show(view: DisplaysView) {
  // An answer can be overtaken by an event
  if (view.revision < (displays()?.revision ?? -1)) return;
  setDisplays(view);
  flush();
}

export const displaysHost: DisplaysHost = {
  setSingleScreenMode: (mode) => commands.setSingleScreenMode(mode),
  openDisplay: (id) => commands.openDisplay(id),
  closeDisplay: (id) => commands.closeDisplay(id),
  setFullscreen: (id, fullscreen) => commands.setDisplayFullscreen(id, fullscreen),
  assignPlayer: (playerId, display) => commands.assignPlayer(playerId, display),
};
