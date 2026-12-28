/** Whether the remote, the mouse or Tab was used a moment ago: what is rarely needed shows only then. */
import { createSignal } from "solid-js";

/** As long as it stays after the last move. */
const STAYS_MS = 10_000;

const [used, setUsed] = createSignal(false);
export { used as remoteUsed };

let hides: ReturnType<typeof setTimeout> | undefined;
let at = "";

function moved() {
  setUsed(true);
  clearTimeout(hides);
  hides = setTimeout(() => setUsed(false), STAYS_MS);
}

export function watchRemote() {
  window.addEventListener("keydown", moved, true);
  window.addEventListener("pointerdown", moved, true);
  // Also sent when the page changes under a mouse that lies still
  window.addEventListener(
    "pointermove",
    (event) => {
      const now = `${event.screenX} ${event.screenY}`;
      if (at && now !== at) moved();
      at = now;
    },
    true,
  );
}
