/**
 * `--check-part phones`: the DJ's phone runs a song and a guest's phone rates it (tools/phone.py, over the Wi-Fi's own door).
 * The window only opens the songbook, and looks at what comes of it. Started by tools/phones-check.sh.
 */

import { chooseLanguage, setMode } from "./app-state";
import { commands } from "./bindings";
import { all, click, expect, one, picture, press, until } from "./check-tools";
import { numbers, rows, scanning } from "./library/state";
import { sessions } from "./party/sessions";
import { party } from "./party/state";

/** tools/phone.py knows it. Not the usual one: that may be in use on this computer. */
const PORT = 18037;

export async function phoneSteps(report: Record<string, unknown>) {
  await until("songs are there", () => rows().length >= 41 && !scanning(), 90_000);
  setMode("dj");
  await chooseLanguage("en");
  await commands.setSongbookPort(PORT);
  await commands.switchSongbook("Pin", false);
  await commands.switchSongbook("Running", true);

  click('.sidebar [aria-label="Songbook"]', "the songbook");
  const panel = () => one(".ukd-panel")?.textContent ?? "";
  await until("the panel has the DJ page's address", () => panel().includes(`:${PORT}/dj`));
  expect("and speaks of no PIN for it", !panel().includes("it asks for the PIN"));
  // The phone has been in without a PIN by then; from here on it needs the right one
  await until("a guest asks for a song", () => party().requests.length === 1, 30_000);
  await commands.switchSongbook("Pin", true);
  await until("then it does", () => panel().includes("it asks for the PIN") && panel().includes(`:${PORT}/dj`));
  await picture("songbook");
  press("Escape");

  await until("the phone starts a session", () => sessions()?.open?.name === "From the phone", 30_000);
  expect("the status bar says so", !!one(".status-bar")?.textContent.includes("From the phone"));
  const song = rows().find(({ title }) => title === "Party song 35")!.id;
  await until("the phone's song is sung to its end", () => numbers().plays[song] === 1, 60_000);
  await until("a guest's stars are in the library", () => numbers().ratings[song]?.count === 1);
  expect("as they were given", numbers().ratings[song]?.liked === 5 && numbers().ratings[song]?.accuracy === 3);
  await until("the phone ends the session", () => !sessions()?.open && sessions()?.past[0]?.name === "From the phone", 30_000);
  await until("the next song is on stage", () => party().stage.song?.title === "Party song 01", 30_000);
  await until("and stopped", () => party().stage.state === "Score", 30_000);
  press("Escape");
  await until("back to the DJ", () => !one(".game-layer"));
  click('.sidebar [aria-label="Singing sessions"]', "the sessions");
  await picture("sessions");
  press("Escape");
  report.toasts = all(".toasts > *").map((toast) => toast.textContent);
}
