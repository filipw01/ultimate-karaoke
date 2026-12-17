import { render } from "@solidjs/web";
import { App } from "./app";
import { attempt, start } from "./app-state";
import { startEngineState } from "./creator/engine";
import { startCreator } from "./creator/state";
import { startDisplays } from "./displays/state";
import { startLibrary } from "./library/state";
import { startParty } from "./party/state";
import { startAudio } from "./sound/audio";
import { startFailures } from "./sound/failure";
import { startPlayers } from "./sound/player";
import { startSongbook } from "./sound/songbook";

async function main() {
  const info = await start();
  render(() => <App />, document.getElementById("root")!);
  // Other weights of the font are fetched when first used, which would shift the text: fetch them now (spike S5)
  void Promise.all([400, 600].map((weight) => document.fonts.load(`${weight} 16px "Inter Variable"`)));
  const all = [
    startDisplays(), startLibrary(), startParty(), startAudio(), startFailures(), startPlayers(), startSongbook(), startEngineState(), startCreator(),
  ];
  await Promise.all(all.map((part) => attempt<unknown>(part)));
  if (info.check) void (await import("./check")).runCheck(info.check);
}

void main();
