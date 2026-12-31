import { render } from "@solidjs/web";
import { App } from "./app";
import { attempt, say, start } from "./app-state";
import { startEngineState } from "./creator/engine";
import { startCreator } from "./creator/state";
import { startGameLayer } from "./game/state";
import { startLibrary } from "./library/state";
import { startUpdates } from "./panels/updates";
import { startNotices } from "./notices";
import { startSessions } from "./party/sessions";
import { startParty } from "./party/state";
import { startAudio } from "./sound/audio";
import { startFaults } from "./fault";
import { startFailures } from "./sound/failure";
import { startPlayers } from "./sound/player";
import { startSongbook } from "./sound/songbook";
import { startStutter } from "./sound/stutter";
import { t } from "./texts";
import { listenToPhones } from "./tv/pause";
import { startPictures } from "./tv/picture";
import { watchRemote } from "./tv/remote";

/** A song without a picture shows what lies behind it, not the sign for a broken one. */
const showPicture = (is: boolean) => ({ target }: Event) => {
  if (target instanceof HTMLImageElement) target.style.visibility = is ? "" : "hidden";
};

async function main() {
  // Only on the way down: they do not bubble
  document.addEventListener("error", showPicture(false), true);
  document.addEventListener("load", showPicture(true), true);
  const info = await start();
  render(() => <App />, document.getElementById("root")!);
  watchRemote();
  startUpdates();
  // Other weights of the font are fetched when first used, which would shift the text: fetch them now (spike S5)
  void Promise.all([400, 600].map((weight) => document.fonts.load(`${weight} 16px "Inter Variable"`)));
  const all = [
    startFaults(), startStutter(), startNotices(), startGameLayer(), startLibrary(), startParty(), startSessions(), startAudio(), startFailures(), startPlayers(), startSongbook(), startEngineState(), startCreator(), startPictures(), listenToPhones(),
  ];
  await Promise.all(all.map((part) => attempt<unknown>(part)));
  if (info.restored) say("Success", () => t("backup.restored"), () => t("backup.restored_detail"));
  if (info.check) void (await import("./check")).runCheck(info.check);
}

void main();
