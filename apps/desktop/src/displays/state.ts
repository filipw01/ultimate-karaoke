/** Whether the game fills the window, and the songbook's code, as the core has it. */
import { createSignal, flush } from "solid-js";
import { type GameLayer, commands, events } from "../bindings";

const [displays, setDisplays] = createSignal<GameLayer | undefined>(undefined);
export { displays };

export async function startDisplays() {
  await events.gameLayerChanged.listen(({ payload }) => show(payload));
  show(await commands.gameLayer());
}

function show(layer: GameLayer) {
  // An answer can be overtaken by an event
  if (layer.revision < (displays()?.revision ?? -1)) return;
  setDisplays(layer);
  flush();
}
