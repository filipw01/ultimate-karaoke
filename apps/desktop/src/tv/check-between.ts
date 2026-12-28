/**
 * `--check-part between` (tools/between-check.sh): what the TV shows and plays between songs, used as a person does: the music
 * line with the mouse and Tab, the rating columns of the Songs page, the singing sessions found from the TV, and the end of an
 * evening with its summary. The tool measures the sound at the moments this writes down.
 * `awake`: one song is sung, then nobody does anything for as long as the tool says.
 */
import { whenText } from "@uk/sofa";
import { flush } from "solid-js";
import { chooseLanguage, setView, target, view } from "../app-state";
import { commands } from "../bindings";
import { click, expect, one, picture, press, shown, sleep, until } from "../check-tools";
import { gameLayer } from "../game/state";
import { faults } from "./check-boxes";
import { upNext } from "./next";
import { changeQuery, numbers, query, rowCount, rows, scanning, songAt } from "../library/state";
import { sessions } from "../party/sessions";
import { music, party } from "../party/state";
import { audio } from "../sound/audio";
import { card } from "../sound/player";
import { isCodeFullScreen } from "../sound/songbook";
import { t } from "../texts";

const state = () => party().stage.state;
const heard = () => music()?.song?.title;
const line = () => shown(".foot-music")[0];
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
  await until("the result is closed", () => gameLayer()?.isUp === false && !!shown(".foot").length);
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
  expect("Tab begins in the row, at Sing", (document.activeElement as HTMLElement | null)?.dataset.view === "sing");
  for (let i = 0; i < 12 && document.activeElement !== musicSwitch(); i++) press("Tab");
  expect("and goes on to the music's switch", document.activeElement === musicSwitch());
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

  // --- The Songs page ---
  setView("songs");
  await until("the list", () => shown(".ukp-song").length > 0);
  const liked = (row: number) => numbers().ratings[songAt(row)?.id ?? ""]?.liked;
  const quick = (key: string) => shown(`.ukp-quick [data-quick="${key}"]`)[0];
  const sort = (field: string) => shown(`.ukp-filter-rows [data-value="${field}"]`)[0];
  for (const key of ["all", "liked", "sung", "favourites", "duets"]) inSight(quick(key), `the choice ${key}`);
  clickSeen(quick("liked"), "best liked");
  await until("best first", () => query().sortBy === "Liked" && query().descending && liked(0) === 5 && (liked(1) ?? 9) < 5);
  await picture("4-songs-liked");
  clickSeen(quick("sung"), "most sung");
  await until("most sung first", () => query().sortBy === "Plays" && (numbers().plays[songAt(0)?.id ?? ""] ?? 0) >= 2);
  clickSeen(shown('[data-do="filter"]')[0], "filter and sort");
  await until("the sorting", () => !!sort("Liked"));
  clickSeen(sort("Liked"), "by liking");
  clickSeen(sort("Liked"), "again");
  await until("worst first, unrated last", () => !query().descending && (liked(0) ?? 9) < (liked(1) ?? 0) && liked(3) === undefined);
  clickSeen(shown('.ukp-filter-rows [data-do="more"]')[0], "the other ten");
  await until("all of them", () => !!sort("Accuracy"));
  clickSeen(sort("Accuracy"), "by how well it fits");
  await until("best fit first", () => query().sortBy === "Accuracy" && query().descending);
  clickSeen(sort("Ratings"), "by the number of ratings");
  await until("most ratings first", () => numbers().ratings[songAt(0)?.id ?? ""]?.count === 3);
  clickSeen(sort("Liked"), "by liking again");
  clickSeen(shown('[data-do="show"]')[0], "show them");
  await changeQuery({ search: "noise" });
  for (const [scope, hits] of [["All", 4], ["Artist", 1], ["Title", 3]] as const) {
    clickSeen(shown(`.ukp-quick [data-scope="${scope}"]`)[0], `search in ${scope}`);
    await until(`searched in ${scope}`, () => query().searchIn === scope && rowCount() === hits);
    expect(`${scope}: still best first`, liked(0) === undefined || (liked(0) ?? 0) >= (liked(1) ?? 0));
    if (scope === "All") await picture("5-songs-search");
  }
  await changeQuery({ search: "", searchIn: "All" });

  // --- The singing sessions, for somebody who does not know where they are ---
  setView("sing");
  await until("the TV", () => shown(".foot").length > 0);
  const open = shown('.places [data-view="sessions"]')[0];
  expect("the TV names the singing sessions", !!open?.textContent.includes(t("panel.Sessions")));
  clickSeen(open, "singing sessions");
  await until("their page, with tonight", () => view() === "sessions" && !!one('.ukp-evening[aria-current]'));
  await picture("6-sessions");
  clickSeen(shown(".ukp-evening").at(-1), "a past session");
  await until("its scores", () => target("sessions").evening === sessions()!.past.at(-1)!.id && !!one(".ukp-sessions svg, .ukp-sessions canvas") && !!one(".ukp-sessions h2"));
  inSight(one(".ukp-sessions h2") ?? undefined, "the evening's name");
  await picture("7-past-evening");
  clickSeen(one('.ukp-evening[data-evening="all"]') ?? undefined, "all evenings");
  await until("the scores over time", () => target("sessions").evening === "all");
  await sleep(500);
  await picture("8-over-time");
  clickSeen(shown(".ukp-evening").at(-1), "the past session again");
  await removeThePast(marks);
  press("Escape");
  await until("Esc leads to Sing", () => view() === "sing");

  // --- The end of the evening, with the keyboard ---
  for (let i = 0; i < 20 && (document.activeElement as HTMLElement).dataset.do !== "end-evening"; i++) press("Tab");
  press("Enter");
  await until("the question, with Not yet in focus", () => (document.activeElement as HTMLElement | null)?.dataset.do === "no" && !!one("dialog.ukp-question[open]"));
  await picture("10-question");
  expect("nothing has ended yet", sessions()?.open?.id === evening);
  clickSeen(one('dialog.ukp-question [data-do="yes"]') ?? undefined, "end the evening");
  await until("its page comes up by itself", () => view() === "sessions" && target("sessions").evening === evening && !!one(".ukp-ended"));
  expect("no name, holder or queue is left", isEmptied());
  expect("the evening is over", !sessions()?.open && sessions()?.past[0]?.id === evening);
  await picture("11-summary");
  // Longer than the result stayed before (14 s)
  await sleep(18_000);
  expect("it stays", !!one(".ukp-ended") && state() !== "Playing" && state() !== "Countdown");
  await until("the microphone can be used while it stays", () => party().floor.mics.some((mic) => mic.usable));
  press("Enter");
  await until("until somebody says Done", () => !one(".ukp-ended") && view() === "sing");
  await commands.clearQueue();
  await sing("Twenty seconds");
  await until("the next song opens another evening", () => !!sessions()?.open && sessions()!.open!.id !== evening);
}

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
  clickSeen(one('.ukp-evening[data-evening="' + sessions()!.open!.id + '"]') ?? undefined, "tonight");
  await until("the open evening cannot be removed here", () => target("sessions").evening === sessions()!.open!.id && !shown('[data-do="remove-session"]').length);
  clickSeen(one('.ukp-evening[data-evening="' + sessions()!.past[0]!.id + '"]') ?? undefined, "the past session");
  await until("a past one can", () => shown('[data-do="remove-session"]').length === 1);
  const open = () => {
    const button = shown('[data-do="remove-session"]')[0];
    // As with the keyboard: the dialog gives the focus back to it, and then it goes
    button?.focus();
    clickSeen(button, "remove the past session");
  };
  open();
  await until("it asks, with Keep in focus", () => (document.activeElement as HTMLElement | null)?.dataset.do === "no" && !!one("dialog.ukp-question[open]"));
  expect("it names the evening and its songs", !!one("dialog.ukp-question")?.textContent.includes(whenText(t, sessions()!.past[0]!, 5)));
  await picture("8-remove-question");
  clickSeen(one('dialog.ukp-question [data-do="no"]') ?? undefined, "keep it");
  await until("kept", () => !one("dialog.ukp-question"));
  expect("nothing went", sessions()!.past.length === past && plays("Noise 1") >= 2);
  open();
  await until("it asks again", () => !!one("dialog.ukp-question[open]"));
  clickSeen(one('dialog.ukp-question [data-do="yes"]') ?? undefined, "remove it");
  await until("it is gone, and its plays with it", () => sessions()!.past.length === past - 1 && plays("Noise 3") === 0);
  expect("tonight's are as they were", sessions()?.open?.songs !== undefined && plays("Twenty seconds") === tonight);
  expect("the ratings stay", allRatings() === ratings);
  const all = await commands.scoreLines(null);
  expect("the charts have tonight's songs only", all.songs.length > 0 && all.songs.every((song) => Date.parse(song.startedAtUtc) / 1000 > marks.off! - 60));
  await sleep(300);
  expect("the focus is still in the page", !!document.activeElement?.closest(".ukp-sessions"));
  await picture("8-removed");
}

const endButton = () => shown('.foot [data-do="end-evening"]')[0];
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
  await until("it asks", () => !!one("dialog.ukp-question[open]")?.textContent.includes(name!));
  expect("nobody is removed yet", party().evening.length === 4);
  await picture("names-2-remove");
  clickSeen(one('dialog.ukp-question [data-do="yes"]') ?? undefined, "remove");
  await until("the name is gone, from its microphone too", () => party().evening.length === 3 && !party().evening.includes(name!) && !party().floor.mics.some((mic) => mic.holder?.name === name));

  await commands.enqueue(songNamed("Noise 2").id, null);
  await until("between songs the end is there too", () => shown(".tv-between").length > 0 && !!endButton(), 20_000);
  for (const fault of faults()) expect(fault, false);
  await picture("names-3-between");
  // It shows once the remote is used
  press("Shift");
  await sleep(100);
  clickSeen(endButton(), "end the evening");
  await until("it asks first", () => !!one("dialog.ukp-question[open]"));
  expect("it says that there is no summary", !!one("dialog.ukp-question")?.textContent.includes(t("session.end_unsung")));
  expect("nothing is emptied yet", party().evening.length === 3 && upNext()?.song.title === "Noise 2");
  await picture("names-4-end");
  clickSeen(one('dialog.ukp-question [data-do="yes"]') ?? undefined, "end it");
  await until("names, holders and queue are empty", isEmptied);
  await until("the start screen, with nothing left to end", () => shown(".tv-start").length > 0 && !endButton() && !shown(".tv-chip").length);
  await sleep(1500);
  expect("no summary, no session", view() === "sing" && !one("dialog[open]") && !sessions()?.open && sessions()?.past.length === past);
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
  await showsLarge(".tv-start .tv-code", "start");
  await commands.enqueue(songNamed("Noise 2").id, null);
  await until("the small code between songs", () => shown(".tv-add .tv-code-small").length > 0, 20_000);
  await showsLarge(".tv-add .tv-code-small", "between");
}

/** A code on the TV: large by a click and by Enter, gone by a click and by Escape, and the focus back on it. */
async function showsLarge(selector: string, where: string) {
  const code = () => shown(selector)[0]?.closest("button") ?? undefined;
  const large = () => document.querySelector<HTMLElement>(".ukd-full-code") ?? undefined;
  const isShown = () => isCodeFullScreen() && !!large();
  const isGone = () => !isCodeFullScreen() && !large() && document.activeElement === code();
  clickSeen(code(), `the code, ${where}`);
  await until(`${where}: a click shows it large`, isShown);
  await picture(`${where}-large`);
  // It closes as the button of the mouse goes down
  inSight(large(), "the large code");
  large()?.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, cancelable: true }));
  await until(`${where}: a click closes it, the focus on the code`, isGone);
  press("Enter");
  await until(`${where}: Enter shows it large`, isShown);
  press("Escape");
  await until(`${where}: Escape closes it, the focus on the code`, isGone);
  await picture(`${where}-closed`);
}
