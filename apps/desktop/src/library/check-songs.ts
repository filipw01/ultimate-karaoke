/**
 * `--check-part songs` (tools/tv-check.sh with PART=songs): the place Songs with as many songs as the owner has. It scrolls and
 * searches without lag, and what a song's page and tonight's songs promise is done by the core.
 */
import { flush } from "solid-js";
import { chooseLanguage, view } from "../app-state";
import { type SongRow, commands } from "../bindings";
import { all, click, expect, fill, frame, one, painted, picture, press, queueByKey, scroll, sleep, summary, toPlace, type, until } from "../check-tools";
import { party } from "../party/state";
import { card, heard } from "../sound/player";
import { markOf, rowCount, rows, scanning, songById } from "./state";

const songNamed = (title: string) => rows().find((song) => song.title === title)!;
const SUNG = "Party song 01";
/** Of the two seconds in which the display is looked at. */
const SMOOTH = { fps: 50, over25ms: 6 };

async function openSong(title: string) {
  await until("the list is there", () => !!one(".ukp-search input"));
  press("/");
  await type(title);
  press("ArrowDown");
  await until(`${title} is found`, () => !!(document.activeElement as HTMLElement | null)?.dataset.song);
  press("Enter");
  await until(`${title} is open`, () => one(".ukp-song-names h2")?.textContent === title);
}

export async function songsSteps(report: Record<string, unknown>) {
  await until("songs are there", () => rows().length >= 671 && !scanning(), 90_000);
  await until("the evening is known", () => party().revision >= 0 && card() !== undefined);
  await chooseLanguage("en");

  // --- Coming, scrolling, searching ---
  const came = performance.now();
  await toPlace("songs");
  await until("the list", () => all(".ukp-song").length > 5);
  await painted();
  report.comesInMs = Math.round(performance.now() - came);
  expect("it is there at once", Number(report.comesInMs) < 300);
  expect("671 songs, some twenty rows", rowCount() === 671 && all(".ukp-song").length < 40);
  await sleep(500);
  await picture("songs");
  const slow = await scroll(one(".ukp-list")!, 12, 2);
  const fast = await scroll(one(".ukp-list")!, 400, 2);
  report.scroll = { slow, fast };
  for (const [name, run] of Object.entries({ slow, fast })) {
    expect(`${name} scrolling is smooth: ${run.fps} fps, ${run.over25ms} late frames`, run.fps >= SMOOTH.fps && run.over25ms <= SMOOTH.over25ms);
    expect(`${name} scrolling: no empty places (${run.blank})`, run.blank === 0);
  }
  const searches = [];
  for (const text of ["n", "ne", "neon", "neon river", "zolty", "", "party", ""]) searches.push(await type(text));
  report.search = searches;
  report.searchPaintedMs = summary(searches.map((one) => one.paintedMs));
  expect("every letter is answered within 60 ms", searches.every((one) => one.paintedMs < 60));
  expect("without the Polish signs too", searches[4]!.hits > 0);

  // --- Filters together ---
  click('[data-do="filter"]');
  await until("the decades", () => all('.ukp-filter-rows [data-value="1980"]').length === 1);
  const fits = (count: number, those: (song: SongRow) => boolean) => count > 0 && rowCount() === count && rows().filter(those).length === count;
  const said = (value: string) => Number(one(`.ukp-filter-rows [data-value="${value}"] small`)?.textContent);
  for (const [value, those] of [
    ["Polish", (song) => song.language === "Polish"],
    ["1980", (song) => song.language === "Polish" && Math.floor((song.year ?? 0) / 10) === 198],
    ["Rock", (song) => song.language === "Polish" && Math.floor((song.year ?? 0) / 10) === 198 && song.genre === "Rock"],
  ] satisfies [string, (song: SongRow) => boolean][]) {
    const promised = said(value);
    click(`.ukp-filter-rows [data-value="${value}"]`);
    await until(`${value}: the ${promised} songs its button said`, () => fits(promised, those));
  }
  await picture("filters");
  click('[data-do="show"]');
  await until("what is on is said above the list", () => all(".ukp-on [data-on]").map((button) => button.textContent.trim()).join() === "Polish,Rock,1980s");
  await picture("filters-on");
  click('[data-do="clear-filters"]');
  await until("one press clears them", () => rowCount() === 671 && !one(".ukp-on"));

  // --- With the keys ---
  press("/");
  press("ArrowDown");
  await until("the first row has the focus", () => (document.activeElement as HTMLElement).dataset.row === "0");
  const gaps: number[] = [];
  let last = await frame();
  for (let i = 0; i < 60; i++) {
    press("ArrowDown");
    const now = await frame();
    gaps.push(now - last);
    last = now;
  }
  report.keysFrameMs = summary(gaps);
  expect("the ring is on the 61st row and in sight", (document.activeElement as HTMLElement).dataset.row === "60");
  press("End");
  expect("End", (document.activeElement as HTMLElement).dataset.row === "670");
  await queueByKey("Party song 35");
  await queueByKey("Party song 36");

  // --- One song ---
  await openSong(SUNG);
  expect("the first thing to press adds it", (document.activeElement as HTMLElement).dataset.do === "add");
  await picture("song");
  click('[data-do="listen"]');
  await until("it is heard", () => heard()?.song?.title === SUNG && !!heard()?.isPlaying, 10_000);
  expect("the TV's stage does not know of it", party().stage.state !== "Playing");
  one(".ukp-slide")!.focus();
  press("PageDown");
  await until("half a minute further", () => (heard()?.positionSec ?? 0) >= 29);
  click('[data-do="listen"]');
  await until("it pauses", () => !!heard()?.song && !heard()!.isPlaying);
  click('[data-do="favourite"]');
  await until("a favourite", () => markOf(songNamed(SUNG).id).favourite);
  click('[data-do="broken"]');
  await until("broken, and what is wrong can be said", () => markOf(songNamed(SUNG).id).broken && !!one('[data-do="note"]'));
  const note = one<HTMLInputElement>('[data-do="note"]')!;
  note.value = "too quiet";
  note.dispatchEvent(new Event("change", { bubbles: true }));
  await until("the note is kept", () => markOf(songNamed(SUNG).id).note === "too quiet");
  for (const tab of ["numbers", "file", "words"]) {
    click(`[data-tab="${tab}"]`);
    await picture(`song-${tab}`);
  }
  expect("its words are there", !!one(".ukp-scrolls")?.textContent.includes("One two"));

  // --- Who sings ---
  for (const name of ["Ola", "Ben"]) {
    click('[data-do="someone-else"]');
    await until("a name can be written", () => document.activeElement?.matches('[data-do="new-name"]') === true);
    fill(one('[data-do="new-name"]'), name, "the name");
    press("Enter");
    await until(`${name} is here tonight`, () => party().evening.includes(name) && one(`[data-person="${name}"]`)?.ariaPressed === "true");
  }
  click('[data-do="add"]');
  await until("it is in tonight's songs, for these two", () => party().queue.at(-1)?.song.title === SUNG && party().queue.at(-1)!.named.map(({ who }) => who.name).join() === "Ola,Ben");
  await until("the button says so", () => !!one('[data-do="added"]'));
  click('[data-do="added"]');
  await until("the list, with it opened", () => !!one(".ukp-entry.open"));
  await until("listening ends with the page", () => !heard()?.song);
  await picture("queue");

  // --- Tonight's songs ---
  const order = () => party().queue.map((entry) => entry.song.title).join();
  click('.ukp-entry.open [data-do="up"]');
  await until("one further up", () => order() === `Party song 35,${SUNG},Party song 36`);
  await until("the focus went along", () => document.activeElement?.matches('.ukp-entry.open [data-do="up"]') === true);
  click('.ukp-entry.open [data-do="who"]');
  click('.ukp-singers [data-person="Ben"]');
  await until("Ola alone", () => party().queue[1]?.named.map(({ who }) => who.name).join() === "Ola");
  click('.ukp-singers [data-do="everyone"]');
  await until("whoever holds a microphone", () => !party().queue[1]?.named.length);
  click('.ukp-entry.open [data-do="remove"]');
  await until("removed", () => order() === "Party song 35,Party song 36");
  await commands.checkRequest(songNamed("Party song 20").id, "Marta");
  await until("a phone asks", () => !!one("[data-request]")?.textContent.includes("Marta"));
  await picture("request");
  click('[data-request] [data-do="take"]');
  await until("it is taken", () => party().queue.at(-1)?.song.title === "Party song 20" && !party().requests.length);
  click('[data-do="clear-queue"]');
  await until("it asks first", () => !!one("dialog[open]"));
  await picture("clear");
  click('dialog [data-do="yes"]');
  await until("cleared", () => !party().queue.length);

  // --- A duet, and a surprise ---
  await openSong("Duet number 1");
  click(all('[data-person="Ola"]')[0], "Ola, first voice");
  click(all('[data-person="Ben"]')[1], "Ben, second voice");
  click('[data-do="swap"]');
  await picture("duet");
  click('[data-do="add"]');
  await until("the voices are kept", () => party().queue[0]?.named.map(({ who, voice }) => `${who.name} ${voice}`).toSorted().join() === "Ben 0,Ola 1");
  click('[data-do="all-songs"]');
  click('[data-do="surprise"]');
  await until("a surprise", () => !!one('[data-do="another"]'));
  await picture("surprise");
  await openedAnother();

  // --- Nothing found, and Esc step by step ---
  click('[data-do="all-songs"]');
  await until("the list again", () => !!one(".ukp-search input"));
  press("/");
  await type("no such song anywhere");
  await until("it offers to make it", () => !!one('[data-do="make"]'));
  await picture("nothing");
  press("Escape");
  await until("Esc empties the search", () => rowCount() === 671 && view() === "songs");
  press("Escape");
  await until("Esc again leads to Sing", () => view() === "sing");

  // --- Singing at once: the song takes the screen, so it is the last ---
  await toPlace("songs");
  await openSong("Party song 02");
  click('[data-do="sing-now"]');
  await until("it is on the stage, and Sing is there", () => view() === "sing" && party().stage.song?.title === "Party song 02", 20_000);
  expect("the duet still waits", party().queue[0]?.song.title === "Duet number 1");
  await commands.clearQueue();
}

async function openedAnother() {
  const shown = () => one(".ukp-song-names h2")?.textContent;
  const before = shown();
  // Two songs of the same name are not in the made library, but the same song could come: it must not
  click('[data-do="another"]');
  flush();
  await until("another one", () => shown() !== before);
  expect("it can be sung", !markOf(rows().find((song) => song.title === shown())?.id ?? "").broken && !!songById(rows().find((song) => song.title === shown())?.id));
}
