/** The core's clock in the page: every time the core tells is on it. */
import { commands } from "../bindings";

const PINGS = 20;
/** The page's time minus the core's. */
let offsetMs = 0;

/** The quickest answer tells best what the core's clock said when. */
export async function compareClocks() {
  let quickest = Infinity;
  for (let i = 0; i < PINGS; i++) {
    const asked = performance.now();
    const core = await commands.coreNowMs();
    const took = performance.now() - asked;
    if (took < quickest) [quickest, offsetMs] = [took, asked + took / 2 - core];
  }
}

export const coreNowSec = () => (performance.now() - offsetMs) / 1000;
