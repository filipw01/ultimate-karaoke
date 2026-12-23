/**
 * `--check-part tv`: an evening with the keyboard alone, from the start screen through Songs to the TV and back, with a
 * picture of each state of the window (docs/ui, rule 1). Started by tools/tv-check.sh, with tools/evening-songs.py.
 */
import { flush } from "solid-js";
import { chooseLanguage, view } from "../app-state";
import { commands } from "../bindings";
import { click, expect, one, overTheSong, picture, press, type, until } from "../check-tools";
import { rows, scanning, selectedId, songAt, selectedRow } from "../library/state";
import { party } from "../party/state";
import { card } from "../sound/player";
import { startsWhenLoaded } from "./next";

const stage = () => party().stage;
/** Neither the owner's app (8001), nor the trial app (4747), nor the phones check. */
const PORT = 18974;
const isGameUp = () => !!one(".game-layer canvas");

/** Tab to the row, then the arrows to the place, then Enter. */
async function viaRow(to: "sing" | "songs" | "sessions" | "workshop" | "settings") {
  for (let i = 0; i < 60 && !document.activeElement?.closest(".places"); i++) press("Tab");
  expect("Tab reaches the row", !!document.activeElement?.closest(".places"));
  for (let i = 0; i < 6 && (document.activeElement as HTMLElement).dataset.view !== to; i++) press("ArrowRight");
  press("Enter");
  await until(`the row leads to ${to}`, () => view() === to);
  expect("the focus stays on the chosen place", (document.activeElement as HTMLElement | null)?.dataset.view === to);
}

async function queueSong(title: string) {
  press("/");
  await type(title);
  press("ArrowDown");
  await until(`"${title}" has hits`, () => !!document.activeElement?.matches(".catalog") && selectedId() === songAt(0)?.id);
  for (let i = 0; i < 20 && songAt(selectedRow())?.title !== title; i++) press("ArrowDown"), flush();
  const before = party().queue.length;
  press("q");
  await until("pick singers",()=>!!one(".uks-songs dialog footer .go"));
  click(".uks-songs dialog footer .go");
  await until(`Q queues ${title}`, () => party().queue.length === before + 1);
}

export async function tvSteps(report: Record<string, unknown>) {
  await until("songs are there", () => rows().length >= 41 && !scanning(), 90_000);
  await until("the evening is known", () => party().revision >= 0 && card() !== undefined);
  await chooseLanguage("en");
  await until("the app starts on the TV", () => view() === "sing" && !!one(".tv-start"));
  expect("it says how many songs there are", !!one(".foot")?.textContent.includes("songs ready"));
  // The phone page is on, as it is from the start of the app (D12); a port of the check's own
  await commands.setSongbookPort(PORT);
  await commands.switchSongbook("Running", true);
  await until("the start screen has the code and the address", () =>
    !!one(".tv-start .tv-code") && !!one(".tv-start")?.textContent.includes(`:${PORT}`), 20_000);
  await picture("1-start");

  await viaRow("songs");
  await picture("3-songs");
  await queueSong("Party song 35");
  await queueSong("Party song 36");

  await viaRow("sing");
  await until("between the songs: what comes next and after it", () =>
    !!one(".tv-next")?.textContent.includes("Party song 35") && !!one(".tv-then")?.textContent.includes("Party song 36"));
  await until("the first one is loaded by itself, and the TV knows whether it has a picture", () =>
    stage().state === "Loaded" && ["Shown", "None"].includes(one(".tv-between")?.dataset.picture ?? ""), 20_000);
  report.betweenPicture = one(".tv-between")?.dataset.picture;
  expect("the small settings button is there", !!one('.foot [data-do="settings"]'));
  await picture("4-between");

  const focused = document.activeElement;
  report.enterOn = focused ? `${focused.tagName}.${focused.className}` : "none";
  press("Enter");
  report.afterEnter = { wanted: startsWhenLoaded(), state: stage().state, loading: !!stage().loading };
  await until("Enter loads it and starts it", () => stage().state === "Countdown" || stage().state === "Playing", 20_000);
  report.startedAs = { wanted: startsWhenLoaded(), state: stage().state, loading: !!stage().loading, canPlay: card()?.canPlay };
  await until("it is sung", () => stage().state === "Playing", 15_000);
  report.overTheSong = overTheSong();
  expect("nothing is over the song", (report.overTheSong as string[]).length === 0);
  await picture("5-singing");
  press("Escape");
  await until("Esc pauses", () => stage().state === "Paused" && !!one(".tv-pause"));
  await picture("6-paused");
  press("Escape");
  await until("Esc again goes on", () => stage().state === "Playing");
  await until("it ends by itself: the result", () => stage().state === "Score", 30_000);
  await picture("7-result");
  press("Enter");
  await until("Enter: back to the TV, with the next song", () => !isGameUp() && !!one(".tv-next")?.textContent.includes("Party song 36"));
  report.firstSong = "Party song 35";

  press("Enter");
  await until("the second one plays", () => stage().state === "Playing" && stage().song?.title === "Party song 36", 20_000);
  press("Escape");
  await until("paused", () => !!one(".tv-pause"));
  // Continue, from the start, skip: Tab twice, Enter
  press("Tab");
  press("Tab");
  expect("Tab moves to Skip", (document.activeElement as HTMLElement | null)?.dataset.do === "skip");
  press("Enter");
  await until("skipped, without its result: the start screen again", () => !isGameUp() && !!one(".tv-start"), 15_000);
  expect("the start screen has the code again", !!one(".tv-start .tv-code"));
  await picture("8-start-again");

  await viaRow("workshop");
  await until("Workshop queue or first use", () => !!one(".ukc-workshop, .setup"));
  await picture("9-workshop");
  await viaRow("settings");
  await until("the settings", () => !!one(".uks-window nav"));
  await picture("10-settings");
  await viaRow("sessions");
  await picture("11-sessions");
  press("Escape");
  await until("Esc leads to Sing", () => view() === "sing");
  report.queue = party().queue.length;
}
