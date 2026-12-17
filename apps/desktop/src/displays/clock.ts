/** The core's clock in this page: the times of the messages are on it. */
import { commands } from "../bindings";

const QUESTIONS = 20;
/** Core time minus the page's, in ms. */
let aheadMs = 0;

/** The quickest answer is the most exact one. */
export async function compareClocks() {
  let quickest = Infinity;
  for (let i = 0; i < QUESTIONS; i++) {
    const asked = performance.now();
    const core = await commands.coreNowMs();
    const took = performance.now() - asked;
    if (took < quickest) {
      quickest = took;
      aheadMs = core - (asked + took / 2);
    }
  }
}

export const nowCoreSec = () => (performance.now() + aheadMs) / 1000;
