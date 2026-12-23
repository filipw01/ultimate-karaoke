/**
 * `--check-part between` (tools/between-check.sh): what the TV shows and plays between songs, used as a person does: the music
 * line with the mouse and Tab, the rating columns of the Songs page, the singing sessions found from the TV, and the end of an
 * evening with its summary. The tool measures the sound at the moments this writes down.
 * `awake`: one song is sung, then nobody does anything for as long as the tool says.
 */
import { whenText } from "@uk/sofa";
import { flush } from "solid-js";
import { chooseLanguage, panel, setView, view } from "../app-state";
import { commands } from "../bindings";
import { button, click, expect, one, picture, press, shown, sleep, until } from "../check-tools";
import { gameLayer } from "../game/state";
import { faults } from "./check-boxes";
import { upNext } from "./next";
import { changeQuery, numbers, query, rows, scanning, songAt } from "../library/state";
import { openedScores, sessions } from "../party/sessions";
import { music, party } from "../party/state";
import { audio } from "../sound/audio";
import { card } from "../sound/player";
import { t } from "../texts";

const state = () => party().stage.state;
const heard = () => music()?.song?.title;
const line = () => shown(".tv-music")[0];
/** A person can only use what is on the screen with nothing over it; a script's click reaches everything. */
function inSight(element: HTMLElement | undefined, what: string) {
  if (!element) return expect(`there: ${what}`, false);
  const box = element.getBoundingClientRect();
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  const top = document.elementFromPoint(x, y);
  const name = top && `${top.tagName.toLowerCase()}.${top.getAttribute("class")}`;
  expect(`in sight: ${what} (at ${Math.round(x)}, ${Math.round(y)} of ${innerWidth} × ${innerHeight} is ${name})`, element.contains(top));
}
function clickSeen(element: HTMLElement | undefined, what: string) {
  inSight(element, what);
  click(element, what);
}
const musicSwitch = () => line()?.querySelector<HTMLElement>("[role=switch]") ?? undefined;
const songNamed = (title: string) => rows().find((song) => song.title === title)!;

/** The sound now, for the tool: seconds of the clock. */
async function listen(marks: Record<string, number>, name: string, seconds = 3) {
  await sleep(700);
  marks[name] = Date.now() / 1000;
  await sleep(seconds * 1000);
}

/** With the volume as the owner's TV has it, and at full. */
async function atBothVolumes(marks: Record<string, number>, name: string) {
  for (const percent of [20, 100]) {
    await commands.setVolume("Game", percent / 100);
    await listen(marks, `${name} ${percent}`, 2);
  }
}

async function start(title: string) {
  expect(`${title} loads`, (await commands.loadSong({ Library: songNamed(title).id }, true)) === "Loaded");
  await until(`${title} can be played`, () => state() === "Loaded" && !!card()?.canPlay);
  await commands.transport("Play");
  await until(`${title} plays`, () => state() === "Playing", 15_000);
}

async function toTheTv() {
  await commands.backToTv();
  await until("the result is closed", () => gameLayer()?.isUp === false && !!shown(".tv-foot").length);
}

/** To its end, with the voice in the microphone. */
async function sing(title: string) {
  await start(title);
  await until(`${title} is over`, () => state() === "Score", 40_000);
}

async function ready() {
  await until("the songs are there", () => rows().length >= 5 && !scanning(), 30_000);
  await until("the sound is there", () => audio() !== undefined && card() !== undefined && music() !== undefined, 20_000);
  if (!audio()!.output.game.key.includes("uk_check")) throw new Error("the game plays elsewhere");
  await commands.setMic(1, { deviceId: "uk_check_mic", side: "Mono" });
  await commands.setMixMuted(1, true);
  await until("the microphone is there", () => !!audio()!.input.players[0]!.mic?.deviceId.includes("uk_check_mic"));
}

export async function betweenSteps(report: Record<string, unknown>) {
  const marks: Record<string, number> = {};
  report.marks = marks;
  await chooseLanguage("en");
  await ready();

  // --- The music, from a document that says "off" ---
  await until("the switch is on the start screen, off", () => line()?.querySelector("[role=switch]")?.ariaChecked === "false");
  expect("nothing plays", !heard());
  await listen(marks, "off", 2);
  await picture("1-start-music-off");
  press("m");
  await sleep(1000);
  expect("M does nothing", !music()!.isEnabled && !heard());
  clickSeen(musicSwitch(), "the switch");
  await until("it is on: a song plays and its title is there", () => !!heard() && !!line()?.textContent.includes(heard()!));
  await atBothVolumes(marks, "music");
  await picture("2-start-music");
  const first = heard()!;
  press("n");
  await sleep(1000);
  expect("N does nothing", heard() === first);
  expect("no key beside a control", shown(".tv kbd").length === 0);
  (document.activeElement as HTMLElement | null)?.blur();
  press("Tab");
  await until("Tab shows the row", () => !!document.activeElement?.closest(".view-row"));
  for (let i = 0; i < 9 && document.activeElement !== musicSwitch(); i++) press("Tab"), flush();
  expect("and goes on to the music's switch", document.activeElement === musicSwitch() && !one(".view-row"));
  press("Tab");
  const other = shown('[data-do="other-music"]')[0];
  expect("then to another one", !!other && document.activeElement === other);
  await picture("2-focus-other");
  clickSeen(other, "another one");
  await until("another one plays", () => !!heard() && heard() !== first);
  expect("its button stayed, with the focus", other!.isConnected && document.activeElement === other);
  clickSeen(musicSwitch(), "the switch");
  await until("the switch switches it off", () => !music()!.isEnabled && !heard());
  clickSeen(musicSwitch(), "the switch");
  await until("and on", () => !!heard());

  await start("Noise 1");
  expect("no music in a song", !heard() && !line());
  await sleep(1500);
  await atBothVolumes(marks, "song");
  await commands.transport("Stop");
  await until("the song is stopped", () => state() === "Score");
  await until("the music comes back over the result", () => !!heard());
  await toTheTv();
  await listen(marks, "after");

  // --- An evening opens with a voice ---
  await commands.enqueue(songNamed("Noise 2").id, null);
  await sing("Twenty seconds");
  await until("the evening is open", () => sessions()?.open?.songs === 1);
  const evening = sessions()!.open!.id;
  await toTheTv();
  await until("between songs the line is there too", () => !!shown(".tv-between").length && !!line()?.textContent.includes(heard() ?? "?"), 20_000);
  await picture("3-between-music");

  // --- The Songs page --- (the Workshop has a hidden table of the same kind, hence `shown`)
  setView("songs");
  await until("the songs' table", () => shown(".uks-songs .song-row").length > 0);
  const head = (key: "Ratings" | "Liked" | "Accuracy" | "Plays") => shown(".uks-songs .book-head button").find((head) => head.textContent.trim().startsWith(t(`column_name.${key}`)));
  for (const key of ["Plays", "Ratings", "Liked", "Accuracy"] as const) inSight(head(key), `the column ${key}`);
  const liked = (row: number) => numbers().ratings[songAt(row)?.id ?? ""]?.liked;
  clickSeen(head("Liked"), "sort by how they liked it");
  await until("best first", () => query().sortBy === "Liked" && query().descending && liked(0) === 5 && (liked(1) ?? 9) < 5);
  await picture("4-songs-liked");
  clickSeen(head("Liked"), "again");
  await until("worst first, unrated last", () => !query().descending && (liked(0) ?? 9) < (liked(1) ?? 0) && liked(3) === undefined);
  clickSeen(head("Accuracy"), "sort by how well it fits");
  await until("best fit first", () => query().sortBy === "Accuracy" && query().descending);
  clickSeen(head("Ratings"), "sort by the number of ratings");
  await until("most ratings first", () => numbers().ratings[songAt(0)?.id ?? ""]?.count === 3);
  clickSeen(head("Plays"), "sort by how often it was sung");
  await until("most sung first", () => (numbers().plays[songAt(0)?.id ?? ""] ?? 0) >= 2);
  clickSeen(head("Liked"), "by liking again");
  for (const [scope, hits] of [["library.search_in_all", 4], ["library.search_artist", 1], ["library.search_title", 3]] as const) {
    const at = { "library.search_in_all": 0, "library.search_title": 1, "library.search_artist": 2 }[scope];
    clickSeen(shown(".uks-songs .book > header button")[at], scope);
    await changeQuery({ search: "noise" });
    await until(`searched in ${scope}`, () => rowsShown() === hits);
    expect(`${scope}: still best first`, liked(0) === undefined || (liked(0) ?? 0) >= (liked(1) ?? 0));
    if (at === 0) await picture("5-songs-search");
  }
  await changeQuery({ search: "", searchIn: "All" });

  // --- The singing sessions, for somebody who does not know where they are ---
  setView("sing");
  await until("the TV", () => shown(".tv-foot").length > 0);
  const open = shown('.tv-foot [data-do="sessions"]')[0];
  expect("the TV names the singing sessions", !!open?.textContent.includes(t("panel.Sessions")));
  clickSeen(open, "singing sessions");
  await until("their panel", () => panel() === "Sessions" && !!one("section.popover"));
  inSight(one(".popover > .head .icon-button") ?? undefined, "the panel's ✕");
  expect("the focus is in it", !!document.activeElement?.closest("section.popover"));
  await picture("6-sessions");
  clickSeen(one(".ukd-past") ?? undefined, "a past session");
  await until("its summary", () => !!one("dialog.ukd-summary[open] .ukd-scores"));
  for (const part of ["h3", "header .icon-button"]) inSight(one(`dialog.ukd-summary ${part}`) ?? undefined, `the summary's ${part}`);
  await picture("7-past-summary");
  press("PageDown");
  await until("Page Down scrolls to the songs", () => (one("dialog.ukd-summary .ukd-dialog-body")?.scrollTop ?? 0) > 100);
  press("Enter");
  await until("Enter closes it", () => openedScores() === undefined && !one("dialog.ukd-summary"));
  clickSeen(button(t("session.charts"), "section.popover button"), "the charts");
  await until("the charts of the past", () => !!one("dialog.ukd-charts[open] svg"));
  inSight(one("dialog.ukd-charts header .icon-button") ?? undefined, "the charts' ✕");
  await picture("8-charts");
  // The browser's own Escape is what closes a dialog; a made key does not reach it
  one("dialog.ukd-charts")!.dispatchEvent(new Event("cancel", { cancelable: true }));
  await until("closed", () => openedScores() === undefined);
  await removeThePast(marks);
  press("Escape");
  await until("Esc closes the panel", () => !panel());

  // --- The end of the evening, with the keyboard ---
  press("Tab");
  await until("Tab shows the row", () => !!document.activeElement?.closest(".view-row"));
  await picture("9-row");
  for (let i = 0; i < 6 && (document.activeElement as HTMLElement).dataset.do !== "end-evening"; i++) press("ArrowRight"), flush();
  press("Enter");
  await until("the question, with Not yet in focus", () => (document.activeElement as HTMLElement | null)?.dataset.do === "no" && !!one("dialog.question[open]"));
  await picture("10-question");
  expect("nothing has ended yet", sessions()?.open?.id === evening);
  clickSeen(one('dialog.question [data-do="yes"]') ?? undefined, "end the evening");
  await until("its summary comes up by itself", () => openedScores() === evening && !!one("dialog.ukd-summary[open] .ukd-best"));
  expect("no name, holder or queue is left", isEmptied());
  expect("the evening is over", !sessions()?.open && sessions()?.past[0]?.id === evening);
  await picture("11-summary");
  // Longer than the result stayed before (14 s)
  await sleep(18_000);
  expect("it stays", !!one("dialog.ukd-summary[open]") && state() !== "Playing" && state() !== "Countdown");
  press("Enter");
  await until("until somebody closes it", () => !one("dialog.ukd-summary") && view() === "sing");
  await commands.clearQueue();
  await sing("Twenty seconds");
  await until("the next song opens another evening", () => !!sessions()?.open && sessions()!.open!.id !== evening);
}

const rowsShown = () => Number(shown(".uks-songs .catalog")[0]?.getAttribute("aria-rowcount"));

export async function awakeSteps(report: Record<string, unknown>, minutes: number) {
  await ready();
  await sing("Twenty seconds");
  await until("the evening is open", () => sessions()?.open?.songs === 1);
  await toTheTv();
  report.leftAloneAt = Date.now() / 1000;
  await sleep(minutes * 60_000);
  report.endedAt = Date.now() / 1000;
}

/** The evening of yesterday goes with its scores; tonight's stay (rule 22). */
async function removeThePast(marks: Record<string, number>) {
  const past = sessions()!.past.length;
  const plays = (title: string) => numbers().plays[songNamed(title).id] ?? 0;
  // The core gives them in any order
  const allRatings = () => JSON.stringify(Object.entries(numbers().ratings).sort(([a], [b]) => (a < b ? -1 : 1)));
  const [ratings, tonight] = [allRatings(), plays("Twenty seconds")];
  expect("yesterday's songs were counted", plays("Noise 1") >= 2 && tonight >= 1);
  expect("the open evening cannot be removed here", shown('[data-do="remove-session"]').length === past);
  const open = () => clickSeen(shown('[data-do="remove-session"]')[0], "remove the past session");
  open();
  await until("it asks, with Keep in focus", () => (document.activeElement as HTMLElement | null)?.dataset.do === "no" && !!one("dialog.question[open]"));
  expect("it names the evening and its songs", !!one("dialog.question")?.textContent.includes(whenText(t, sessions()!.past[0]!, 5)));
  await picture("8-remove-question");
  clickSeen(one('dialog.question [data-do="no"]') ?? undefined, "keep it");
  await until("kept", () => !one("dialog.question"));
  expect("nothing went", sessions()!.past.length === past && plays("Noise 1") >= 2);
  open();
  await until("it asks again", () => !!one("dialog.question[open]"));
  clickSeen(one('dialog.question [data-do="yes"]') ?? undefined, "remove it");
  await until("it is gone, and its plays with it", () => sessions()!.past.length === past - 1 && plays("Noise 3") === 0);
  expect("tonight's are as they were", sessions()?.open?.songs !== undefined && plays("Twenty seconds") === tonight);
  expect("the ratings stay", allRatings() === ratings);
  const all = await commands.scoreLines(null);
  expect("the charts have tonight's songs only", all.songs.length > 0 && all.songs.every((song) => Date.parse(song.startedAtUtc) / 1000 > marks.off! - 60));
  await sleep(300);
  expect("the focus is still in the panel", !!document.activeElement?.closest("section.popover"));
  await picture("8-removed");
}

const endButton = () => shown('.tv-foot [data-do="end-evening"]')[0];
const isEmptied = () => !party().evening.length && !party().queue.length && !party().floor.mics.some((mic) => mic.holder);

/** Started with four names of tonight (the tool's party.json), and no session open: rule 20. */
export async function namesSteps() {
  await ready();
  await chooseLanguage("en");
  await until("the four names are there", () => shown(".tv-chip").length === 4, 20_000);
  expect("nothing was sung", !sessions()?.open);
  const past = sessions()?.past.length;
  await picture("names-1-start");
  for (const fault of faults()) expect(fault, false);

  const [name] = party().evening;
  clickSeen(shown(".tv-chip")[0], "the first name");
  await until("it asks", () => !!one("dialog.question[open]")?.textContent.includes(name!));
  expect("nobody is removed yet", party().evening.length === 4);
  await picture("names-2-remove");
  clickSeen(one('dialog.question [data-do="yes"]') ?? undefined, "remove");
  await until("the name is gone, from its microphone too", () => party().evening.length === 3 && !party().evening.includes(name!) && !party().floor.mics.some((mic) => mic.holder?.name === name));

  await commands.enqueue(songNamed("Noise 2").id, null);
  await until("between songs the end is there too", () => shown(".tv-between").length > 0 && !!endButton(), 20_000);
  for (const fault of faults()) expect(fault, false);
  await picture("names-3-between");
  clickSeen(endButton(), "end the evening");
  await until("it asks first", () => !!one("dialog.question[open]"));
  expect("it says that there is no summary", !!one("dialog.question")?.textContent.includes(t("session.end_detail_unsung")));
  expect("nothing is emptied yet", party().evening.length === 3 && upNext()?.song.title === "Noise 2");
  await picture("names-4-end");
  clickSeen(one('dialog.question [data-do="yes"]') ?? undefined, "end it");
  await until("names, holders and queue are empty", isEmptied);
  await until("the start screen, with nothing left to end", () => shown(".tv-start").length > 0 && !endButton() && !shown(".tv-chip").length);
  await sleep(1500);
  expect("no summary, no session", openedScores() === undefined && !one("dialog[open]") && !sessions()?.open && sessions()?.past.length === past);
  await picture("names-5-empty");
}

/** The same file, but from another day: that evening is over. */
export async function oldNamesSteps() {
  await ready();
  await until("the start screen", () => shown(".tv-start").length > 0);
  await sleep(1500);
  expect("nobody of another day is there, and nothing is left to end", isEmptied() && !shown(".tv-chip").length && !endButton());
  await picture("names-old");
}

/** The start screen as full as at a party: four microphones and four singers, who join as phones do (the tool). */
export async function startSteps() {
  await ready();
  await commands.switchSongbook("Running", true);
  await until("the code to scan", () => shown(".tv-start .tv-code").length > 0, 20_000);
  await until("four microphones", () => shown(".tv-mic").length === 4, 20_000);
  await until("four singers", () => shown(".tv-chip").length === 4, 20_000);
  for (const [isOn, name] of [[false, "music-off"], [true, "music-on"]] as const) {
    if (music()?.isEnabled !== isOn) clickSeen(musicSwitch(), "the switch");
    await until(name, () => music()?.isEnabled === isOn && (!isOn || !!heard()));
    await picture(`start-${name}`);
    for (const code of ["pl", "en"]) {
      await chooseLanguage(code);
      flush();
      await sleep(300);
      for (const fault of faults()) expect(`${code}, ${name}: ${fault}`, false);
    }
  }
}
