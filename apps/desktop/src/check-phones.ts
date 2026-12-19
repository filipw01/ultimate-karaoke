import { commands } from "./bindings";
import { one, until } from "./check-tools";
import { rows, scanning } from "./library/state";
import { party } from "./party/state";

/** tools/sofa-check.sh runs the browser outside KWin and adds the last name when it exits. */
export async function sofaSteps() {
  await until("four songs indexed", () => rows().length === 4 && !scanning(), 30_000);
  await commands.setSongbookPort(18976);
  await commands.switchSongbook("Pin", false);
  await commands.switchSongbook("Running", true);
  await until("the check server is up", () => !!one(".tv-start")?.textContent.includes(":18976"));
  await commands.checkReport("ready", "{}");
  await until("the phone check finished", () => party().evening.includes("Check finished"), 180_000);
}
