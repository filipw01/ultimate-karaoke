/**
 * `--check-part evening`: an evening's bookkeeping, with tools/evening-songs.py and tools/fake-usdb. Run it twice on one
 * data folder: the first run fills the queue, the second one finds everything as it was left.
 */

import { emit } from "@tauri-apps/api/event";
import { flush } from "solid-js";
import { changeSettings, chooseLanguage, panel, setView, settings, view } from "./app-state";
import { commands, events } from "./bindings";
import { all, click, expect, fill, leaveTheSettings, one, openInSettings, overTheSong, picture, press, problems, round, scroll, sleep, summary, type, until } from "./check-tools";
import { NO_FILTERS } from "./library/filters";
import { SEARCH_ID } from "./library/library";
import { changeMark, changeQuery, detailsId, numbers, result, rowCount, rows, scanning, selectedId, selectedRow, songAt, sources } from "./library/state";
import { sessions } from "./party/sessions";
import { card, heard } from "./sound/player";
import { GAME_FRAMES } from "./sound/stutter";
import { activePlayers, failures, isSinging, music, party, usdb } from "./party/state";
import { askForLanguage } from "./panels/first-language";
import { language } from "./texts";

const FAKE_USDB = "http://127.0.0.1:8033";
/** In `editor.json` of the check's data folder, where the next run finds it. */
const LEFT = "check-evening";

const queue = () => party().queue;
const stage = () => party().stage;
const entryOf = (id: number, part: string) => `[data-entry="${id}"] [data-do="${part}"]`;
const close = () => void one("dialog")?.dispatchEvent(new Event("cancel", { cancelable: true }));
/** A button of the Game Player card, by a part of its name. */
const inCard = (selector: string, name: string) =>
  all(`.ukd-player ${selector}`).find((b) => [b.ariaLabel, b.title, b.textContent].some((text) => text?.toLowerCase().includes(name.toLowerCase())));
const inQueue = (title: string) => queue().find((entry) => entry.song.title === title)!;

/** What has to survive a restart. */
const kept = () =>
  JSON.stringify({
    players: activePlayers(),
    newSongsFor: party().newSongsFor,
    queue: queue().map(({ song, guest, who, singers }) => [song.id, guest?.name, who, singers]),
    requests: party().requests.map(({ song, guest }) => [song.id, guest.name]),
    failures: [...failures().keys()],
    usdb: [usdb()?.hasLogin, usdb()?.enabled, usdb()?.texts.mode, usdb()?.texts.onDisk],
    settings: settings(),
  });

/** As a DJ does it: the search, ↓ to the hits. */
async function find(title: string) {
  // The table is on the Songs page
  if (view() !== "songs") setView("songs"), flush();
  const text = `${rows().find((song) => song.title === title)?.artist} ${title}`;
  press("/");
  await type(text);
  press("ArrowDown");
  await until(`"${text}" has hits`, () => document.activeElement?.id !== SEARCH_ID && selectedId() === songAt(0)?.id);
  for (let i = 0; i < 20 && songAt(selectedRow())?.title !== title; i++) press("ArrowDown"), flush();
  expect(`"${text}" finds its song`, songAt(selectedRow())?.title === title);
}

async function singsNext(players: number[]) {
  click(".players .chip-button:not([data-player])", "everyone");
  await until("new songs are for everyone", () => party().newSongsFor.length === 0);
  for (const [i, id] of players.entries()) {
    click(`.players [data-player="${id}"]`, `player ${id}`);
    await until(`player ${id} is one of them`, () => party().newSongsFor.length === i + 1);
  }
  await until(`new songs are for ${players}`, () => String(party().newSongsFor) === String(players));
}

export async function eveningSteps(report: Record<string, unknown>) {
  await until("songs are there", () => rows().length >= 41 && !scanning(), 90_000);
  await until("the evening is known", () => party().revision >= 0 && usdb() !== undefined);
  setView("songs");
  await chooseLanguage("en");
  const left = await commands.editorSetting(LEFT);
  if (left) return await afterTheRestart(report, left);

  await players();
  await twentySongs(report);
  await order();
  await voices();
  await guests();
  await onStage();
  await usdbSongs(report);
  await settingsOfTheDj();
  await whenSomethingIsWrong();
  await languages();
  await changeQuery(NO_FILTERS);
  report.queue = queue().map(({ song, singers, guest }) => `${song.artist} – ${song.title}: ${singers.map((s) => s.playerId)} ${guest?.name ?? ""}`);
  await commands.saveEditorSetting(LEFT, kept());
}

async function players() {
  while (activePlayers().length > 1) {
    const before = activePlayers().length;
    click('[data-do="fewer"]');
    await until("a player goes", () => activePlayers().length === before - 1);
  }
  expect("the last player stays", one<HTMLButtonElement>('[data-do="fewer"]')!.disabled);
  for (const count of [2, 3]) {
    click('[data-do="more"]');
    await until(`${count} players`, () => activePlayers().length === count);
  }
  expect("new songs are for everyone", party().newSongsFor.length === 0);
  expect("an empty queue says so", !!one(".queue")?.textContent.includes("Queue is empty"));
  await picture("1-players");
}

async function twentySongs(report: Record<string, unknown>) {
  const whose = [[1], [2], [3], [1, 2], []];
  const times: number[] = [];
  for (let i = 0; i < 20; i++) {
    const players = whose[i % whose.length]!;
    if (String(players) !== String(party().newSongsFor)) await singsNext(players);
    const title = i === 4 ? "Duet number 1" : `Party song ${String(i + 1).padStart(2, "0")}`;
    await find(title);
    const start = performance.now();
    press("q");
    await until(`${title} is queued`, () => queue().length === i + 1);
    times.push(performance.now() - start);
    const { song, singers } = queue()[i]!;
    // Without a choice a duet is for the first two
    const expected = song.isDuet ? [1, 2] : players.length ? players : [1, 2, 3];
    expect(`${title} is for ${expected}`, song.title === title && String(singers.map((s) => s.playerId)) === String(expected));
  }
  report.enqueueMs = summary(times);
  await singsNext([]);

  // From the menu for one player alone
  await find("Party song 25");
  one(".song-row.selected")!.dispatchEvent(new MouseEvent("contextmenu", { clientX: 500, clientY: 300, bubbles: true }));
  flush();
  await picture("2-menu");
  click('.menu [data-player="2"]', "for player 2 alone");
  await until("the menu queues for one", () => queue().length === 21 && String(queue()[20]!.who.players) === "2");
  await picture("3-twenty-songs");
}

async function order() {
  const titles = () => queue().map((entry) => entry.song.title);
  const last = queue()[20]!;
  click(entryOf(last.id, "up"));
  await until("up is one place up", () => queue()[19]!.id === last.id);
  click(entryOf(last.id, "down"));
  await until("down is back", () => queue()[20]!.id === last.id);

  // The last one is dragged to the top: the list is scrolled there meanwhile
  const list = one(".party-entries")!;
  list.scrollTop = list.scrollHeight;
  const grip = one(`[data-entry="${last.id}"] .grip`)!;
  // Made-up pointers cannot be captured
  grip.setPointerCapture = () => {};
  const point = (name: string, y: number) => {
    grip.dispatchEvent(new PointerEvent(name, { bubbles: true, cancelable: true, button: 0, pointerId: 1, clientX: 1650, clientY: y }));
    flush();
  };
  const { top, bottom } = grip.getBoundingClientRect();
  point("pointerdown", (top + bottom) / 2);
  const { top: ceiling } = list.getBoundingClientRect();
  for (let i = 0; i < 400 && list.scrollTop > 0; i++) point("pointermove", ceiling + 5);
  point("pointermove", ceiling + 5);
  expect("the list scrolls while dragging", list.scrollTop === 0);
  expect("a line shows where it lands", !!one(".party-entry.above") && !!one(".party-entry.dragged"));
  await picture("4-dragged");
  point("pointerup", ceiling + 5);
  await until("a dragged song lands at the top", () => queue()[0]!.id === last.id);
  expect("nobody else moved", titles()[1] === "Party song 01" && titles()[20] === "Party song 20" && !one(".dragged"));

  click(entryOf(last.id, "remove"));
  await until("a song is removed", () => queue().length === 20 && titles()[0] === "Party song 01");
}

async function voices() {
  const duet = () => inQueue("Duet number 1");
  const voiceOf = (player: number) => duet().singers.find((singer) => singer.playerId === player)?.voice;
  click(entryOf(duet().id, "who"));
  await until("the names of the voices are there", () => !!one("dialog.who")?.textContent.includes("Ben"));
  await picture("5-voices");
  const voice = (player: number, choice: number) => one(`dialog [data-player="${player}"] button:nth-child(${choice})`)!;
  click(voice(3, 3), "player 3 does not sing");
  await until("two sing", () => duet().singers.length === 2);
  click(voice(1, 2), "player 1 sings voice 2");
  await until("both sing voice 2", () => duet().singers.every((singer) => singer.voice === 1));
  click(voice(2, 1), "player 2 sings voice 1");
  await until("the voices are chosen", () => voiceOf(1) === 1 && voiceOf(2) === 0);
  click(all("dialog .foot .button").find((b) => b.textContent.includes("Swap")), "Swap");
  await until("the voices are swapped", () => voiceOf(1) === 0 && voiceOf(2) === 1);
  close();
  await until("the dialog closes", () => !one("dialog"));

  const solo = inQueue("Party song 01");
  click(entryOf(solo.id, "who"));
  click('dialog [data-player="3"]', "player 3 too");
  await until("a solo is for both", () => String(inQueue("Party song 01").who.players) === "1,3");
  await picture("5-solo");
  close();
  await until("the dialog closes", () => !one("dialog"));
}

async function guests() {
  const ask = (title: string, guest: string) => commands.checkRequest(rows().find((song) => song.title === title)!.id, guest);
  await ask("Party song 30", "Zoé");
  await ask("Party song 31", "Tomek");
  await ask("Party song 32", "ゆき");
  await until("three guests ask", () => party().requests.length === 3 && all(".requests .party-entry").length === 3);
  await picture("6-requests");
  const of = (guest: string, part: string) => `[data-request="${party().requests.find((r) => r.guest.name === guest)!.id}"] [data-do="${part}"]`;
  click(of("Zoé", "accept"));
  await until("an accepted song is in the queue, with its guest", () => queue().at(-1)!.guest?.name === "Zoé" && queue().length === 21);
  click(of("Tomek", "dismiss"));
  await until("one request is left", () => party().requests.length === 1);
}

async function backToDj() {
  press("Escape");
  await until("back to the DJ", () => !one(".game-layer"));
}

async function onStage() {
  expect("at first the card is closed", !one(".ukd-player"));
  const first = queue()[0]!;
  click('[data-do="load-next"]');
  await until("the next song is on stage", () => stage().song?.id === first.song.id && stage().state === "Loaded");
  expect("and has left the queue", queue().length === 20 && queue()[0]!.id !== first.id);
  await until("the card shows it", () => !!one(".ukd-player")?.textContent.includes(first.song.title));
  expect("it can be played", card()!.canPlay);

  openInSettings("Singing sessions");
  fill(one<HTMLInputElement>(".popover input"), "Friday", "the session's name");
  click(all(".popover .button").find((b) => b.textContent.includes("Start")), "start a session");
  await until("a session runs", () => sessions()?.open?.name === "Friday");
  press("Escape");
  await until("Esc closes the panel, the settings stay", () => !one(".popover") && view() === "settings");
  press("Escape");
  await until("Esc again: back to the songs", () => view() === "songs" && !!one(".status-bar")?.textContent.includes("Friday"));

  click(inCard(".ukd-text-button", "Lyrics"), "the rules");
  fill(one<HTMLInputElement>('.ukd-rules input[type="range"]'), "2", "hide lyrics");
  await until("lyrics are hidden, and it says which", () => card()!.lyricsHiding === "EveryThirdWord" && !!one(".ukd-hidden-name")?.textContent.includes("every third word"));
  click('.ukd-rules [role="switch"]', "speed round");
  await until("a speed round", () => card()!.speedRound);
  click('.ukd-rules [role="switch"]', "no speed round");
  await until("no speed round", () => !card()!.speedRound);
  press("Escape");
  click(inCard("button", "countdown"), "Play");
  await until("it counts down", () => stage().state === "Countdown" && isSinging());
  await until("the game fills the window", () => !!one(".game-layer canvas"));
  await until("it plays", () => stage().state === "Playing", 15_000);
  expect("the TV follows the song", view() === "sing");
  expect("nothing can be loaded now", one<HTMLButtonElement>('[data-do="load-next"]')!.disabled);
  const over = overTheSong();
  expect(`nothing is over the song${over.length ? `: ${over.join(", ")}` : ""}`, over.length === 0);
  await picture("7-playing");
  press("4");
  flush();
  expect("no panel opens over it", panel() === undefined);
  press("Escape");
  await until("Esc pauses, with the pause screen", () => stage().state === "Paused" && !!one(".tv-pause"));
  await picture("7-paused");
  click('.tv-pause [data-do="settings"]', "the settings from the pause screen");
  await until("the settings lie over the paused song", () => !!one(".settings-page") && stage().state === "Paused");
  const locked = all<HTMLButtonElement>(".settings-tiles button").filter((button) => button.disabled).map((button) => button.ariaLabel);
  expect("sound and microphones are locked", locked.length === 2);
  await picture("7-paused-settings");
  press("Escape");
  await until("Esc: back to the pause screen", () => !one(".settings-page") && !!one(".tv-pause"));
  press(" ");
  await until("Space goes on", () => stage().state === "Playing" && !one(".tv-pause"));
  press(" ");
  await until("Space pauses", () => stage().state === "Paused");
  press("Escape");
  await until("Esc goes on", () => stage().state === "Playing");
  press("e", "", true);
  await until("Ctrl+E: the scores", () => stage().state === "Score");
  await until("the song is in the session", () => sessions()?.open?.songs === 1);
  expect("it was not sung half way", numbers().plays[first.song.id] === undefined);
  await backToDj();
  expect("the song is still at its scores", stage().state === "Score");
  await until("the TV is between the songs", () => !!one(".tv-between")?.textContent.includes(queue()[0]!.song.title));
  await picture("7-between");
  press("s", "", true);
  await until("Ctrl+S: the start view", () => stage().state === "Loaded" || stage().state === "Idle");

  // To its end: that one counts
  await find("Party song 35");
  press("l");
  await until("a short song is loaded", () => stage().song?.title === "Party song 35" && stage().state === "Loaded" && card()!.canPlay);
  press("p", "", true);
  await until("it ends by itself", () => stage().state === "Score", 20_000);
  await until("it was sung once", () => numbers().plays[stage().song!.id] === 1 && sessions()?.open?.songs === 2);
  await backToDj();
  await changeQuery({ ...NO_FILTERS, sortBy: "Plays", descending: true });
  expect("the most sung is the first", songAt(0)?.title === "Party song 35");
  openInSettings("Singing sessions");
  await picture("7-session");
  click(all(".popover .button").find((b) => b.textContent.includes("End")), "end the session");
  await until("the session is over, and its summary open", () => !sessions()?.open && !!one("dialog")?.textContent.includes("Party song 35"));
  await picture("7-summary");
  close();
  await until("the summary is closed", () => !one("dialog"));
  click(all(".popover .button").find((b) => b.textContent.includes("chart")), "the charts");
  await until("the charts are open", () => !!one("dialog"));
  await picture("7-charts");
  close();
  await until("the charts are closed", () => !one("dialog"));
  leaveTheSettings();
  await changeQuery({ sortBy: "Artist", descending: false });
  await commands.transport("Home");

  // A song that cannot be loaded keeps a mark that says why
  await find("No audio here");
  press("l");
  await until("a song without audio fails", () => failures().has(selectedId()!), 15_000);
  expect("the mark is in the table", !!one(".song-row.selected .main-cell .bad"));
  await until("it is told why", () => !!one("dialog.failure")?.textContent.includes("song.wav"));
  await picture("8-failure");
  close();
  await until("the failure is closed", () => !one("dialog"));
  press("i");
  await until("the details say why", () => !!one("dialog .body p.bad")?.textContent.startsWith("Could not be loaded on"));
  await picture("8-failed");
  close();
  await until("the details close", () => detailsId() === undefined);

  // A blacklisted one asks first
  await find("Party song 33");
  const song = selectedId()!;
  await changeMark(song, { blacklisted: true });
  press("l");
  await until("a blacklisted song asks", () => !!one("dialog.confirm"));
  await picture("8-blacklisted");
  click('[data-do="load-anyway"]');
  await until("and loads with a yes", () => stage().song?.id === song);

  // The DJ listens to a song before the guests do
  await find("Party song 34");
  press("Enter");
  await until("it plays in the DJ's headphones", () => !!one(".right-panel")?.textContent.includes("Party song 34") && heard()!.isPlaying, 15_000);
  await picture("8-preview");
  press(" ");
  await until("Space pauses it", () => !heard()!.isPlaying);
  await commands.closePreview();
  await panels();
}

/** One picture of each panel that has sound or guests to set. */
async function panels() {
  for (const [key, name] of [["3", "output"], ["4", "input"], ["6", "songbook"]] as const) {
    press(key);
    flush();
    await until(`the panel ${name} is there`, () => (one(".popover")?.textContent.length ?? 0) > 40);
    await picture(`8-panel-${name}`);
    press("Escape");
    await until(`the panel ${name} closes`, () => !one(".popover"));
  }
}

async function usdbSongs(report: Record<string, unknown>) {
  press("2");
  flush();
  await until("USDB can be reached", () => !!one(".usdb-card .login"));
  await picture("9-usdb-login");
  const login = (name: string, password: string) => {
    fill(one('.login [name="username"]'), name, "user name");
    fill(one('.login [name="password"]'), password, "password");
    click('.login [type="submit"]', "Connect");
  };
  login("dj", "wrong");
  await until("a wrong password is refused", () => !!usdb()?.status.includes("rejected"));
  expect("and not kept", !usdb()!.hasLogin);
  await until("the form can be used again", () => !one<HTMLButtonElement>('.login [type="submit"]')?.disabled);
  const start = performance.now();
  login("dj", "sesame");
  await until("the catalog comes", () => !!usdb()?.syncing && usdb()!.songs > 2000, 20_000);
  await picture("9-usdb-syncing");
  await until("the catalog is there", () => !usdb()!.syncing && usdb()!.songs === 28_000, 120_000);
  report.firstSyncMs = round(performance.now() - start);
  await until("its songs are in the library", () => rows().length >= 28_041 && result()?.total === rows().length, 20_000);
  report.songsWithUsdb = rows().length;

  click('[data-do="sync"]');
  await until("three songs are new", () => !usdb()!.syncing && usdb()!.songs === 28_003, 20_000);
  await until("and in the library", () => rows().some((song) => song.title === "Brand new 3"));
  await picture("9-usdb-synced");
  press("Escape");

  // The large library: the same table, the same search
  const typing = [];
  for (const text of ["a", "am", "amb", "ember", "ember fj", "party", "zzzq", ""]) typing.push(await type(text));
  report.typing = typing;
  report.scrollEveryRowNew = await scroll(one(".table")!, 5000, 3);
  one(".table")!.scrollTop = 0;

  const source = all(".top-bar .dropdown > button").at(-1)!;
  source.click();
  flush();
  click(all('.list [role="option"]').find((option) => option.textContent.startsWith("USDB")), "the source USDB");
  await until("only USDB songs", () => result()?.order.length === 28_003);
  await picture("10-usdb-filter");

  // A song's text is fetched when somebody wants to see or sing it
  await find("Brand new 1");
  const song = selectedId()!;
  press("i");
  await until("the text of a USDB song", () => !!one("dialog pre")?.textContent.includes("#TITLE:Brand new 1"));
  await picture("10-usdb-details");
  click('dialog [data-do="enqueue"]');
  await until("it is queued", () => queue().at(-1)!.song.id === song);
  close();
  await until("the details are closed", () => !one("dialog"));

  // #100: no link to a video. #101: deleted there
  await find(songNumber(100));
  press("l");
  await until("a song without video fails", () => failures().has(selectedId()!) && !!one("dialog.failure"));
  close();
  await until("the failure is closed", () => !one("dialog"));
  await find(songNumber(101));
  press("l");
  await until("a deleted song is told", () => !!one("dialog.failure")?.textContent.includes("no song text for #101"));
  close();
  await until("the failure is closed", () => !one("dialog"));

  // The texts of all favourites
  for (const number of [8, 9]) await changeMark(`usdb::${number}`, { favourite: true });
  press("2");
  flush();
  click('[name="texts"][value="Favourites"]', "also all favourites");
  await until("the favourites' texts are wanted", () => usdb()!.texts.mode === "Favourites" && usdb()!.texts.target === 2);
  await until("a text comes every 1.5 s", () => usdb()!.texts.complete, 20_000);
  expect("the texts are on the disk", usdb()!.texts.onDisk >= 4);
  click('[name="texts"][value="All"]', "all USDB songs");
  await until("all texts are wanted", () => usdb()!.texts.target === 28_003 && usdb()!.texts.active, 10_000);
  await until("the progress is under the library", () => !!one(".status-bar")?.textContent.includes("Song texts"));
  click('[data-do="pause-texts"]');
  await until("the download pauses", () => usdb()!.texts.paused);
  await picture("11-usdb-texts");
  click('[name="texts"][value="Favourites"]', "only the favourites again");
  await until("only the favourites again", () => usdb()!.texts.mode === "Favourites");
  press("Escape");
  await offline(report);
}

const songNumber = (number: number) => rows().find((song) => song.id === `usdb::${number}`)!.title;

async function offline(report: Record<string, unknown>) {
  const start = performance.now();
  await fetch(`${FAKE_USDB}/fake/offline/26`, { mode: "no-cors" });
  await until("offline is noticed", () => usdb()?.online === false, 25_000);
  report.offlineNoticedMs = round(performance.now() - start);
  await find("Brand new 2");
  await until("its songs are greyed", () => !!one(".song-row.selected.unavailable") && sources().some((s) => s.id === "usdb" && !s.available));
  const entry = queue().at(-1)!;
  expect("also in the queue, with the reason", !!entry.song.unavailable && !!one(`[data-entry="${entry.id}"].unavailable`));
  expect("the queue can't load it", one<HTMLButtonElement>(`[data-entry="${entry.id}"] [data-do="load"]`)!.disabled);
  press("q");
  await until("a key says why", () => !!one(".toasts")?.textContent.includes("USDB songs need the internet"));
  press("i");
  await until("the details still open", () => !!one(".details .foot"));
  expect("but play nothing", ["preview", "enqueue", "load"].every((act) => one<HTMLButtonElement>(`.details [data-do="${act}"]`)!.disabled));
  await picture("12-offline");
  close();
  await until("the details are closed", () => !one("dialog"));
  expect("it was not queued, and is not marked as broken", queue().at(-1)!.id === entry.id && !failures().has(selectedId()!));
  await until("back online", () => usdb()?.online === true, 30_000);
  await until("its songs can be used again", () => queue().at(-1)!.song.unavailable === null && !one(".song-row.selected.unavailable"));
  press("q");
  await until("it can be queued", () => queue().at(-1)!.song.title === "Brand new 2");
}

async function settingsOfTheDj() {
  press("7");
  flush();
  click(all(".popover .toggle").find((toggle) => toggle.ariaLabel === "Reduce effects"), "Reduce effects");
  await until("the settings are chosen", () => settings().reduceEffects);
  one(".popover .body")!.scrollTop = 9999;
  await picture("13-settings");
  click('[data-do="about"]');
  await until("About says what is new", () => all(".about li").length > 2);
  await picture("13-about");
  close();
  await until("About is closed", () => !one("dialog"));
  press("Escape");
  await musicBetweenSongs();
}

/** The hint after a song that stuttered, once; and a fault in the core. */
async function whenSomethingIsWrong() {
  const hint = () => all(".toast").find((toast) => toast.textContent.includes("stuttered"));
  await changeSettings({ reduceEffects: false });
  await emit(GAME_FRAMES, { frames: 6000, slow: 12 });
  await emit(GAME_FRAMES, { frames: 6000, slow: 900 });
  await until("a game that stuttered is told", () => !!hint());
  await picture("13-stutter");
  click([...hint()!.querySelectorAll("button")].find((button) => button.textContent === "Ignore"), "Ignore");
  await until("the hint goes", () => !hint());
  await emit(GAME_FRAMES, { frames: 6000, slow: 900 });
  await sleep(300);
  expect("it is said only once", !hint());
  await changeSettings({ reduceEffects: true });

  await events.notCalibrated.emit({ title: "Mics not calibrated", detail: "" });
  const calibrate = () => all<HTMLButtonElement>(".toast button").find((button) => button.textContent === "Calibrate");
  await until("the notice offers to calibrate", () => !!calibrate());
  click(calibrate(), "Calibrate");
  await until("that opens Audio Input", () => panel() === "AudioInput" && !calibrate());
  press("Escape");

  await events.fault.emit({ what: "a fault for the check" });
  await until("a fault is told", () => !!one("dialog.failure")?.textContent.includes("Something went wrong"));
  await picture("13-fault");
  close();
  await until("its window closes", () => !one("dialog.failure"));
  await events.fault.emit({ what: "a fault for the check" });
  await sleep(300);
  expect("the same fault is told once", !one("dialog.failure"));
}

/** The outputs are at 0 in this check. */
async function musicBetweenSongs() {
  const turn = () => click(".music .toggle", "Background music");
  expect("a check starts without music", music()?.isEnabled === false);
  turn();
  await until("the music is on", () => !!music()?.isEnabled);
  if (!stage().song) {
    await until("a song is heard and named", () => !!music()?.song && one(".music p")!.textContent.includes(music()!.song!.title), 20_000);
    await picture("13-music");
  }
  turn();
  await until("the music is off, its title gone", () => music()?.isEnabled === false && !music()!.song && !one(".music p"));
}

/** No missing text and no cut one: pictures of the panels with the longest words. */
async function languages() {
  askForLanguage();
  await until("the first start asks for the language", () => all(".first-language [role=radio]").length === 2);
  click('.first-language [lang="pl"]', "Polski");
  await until("one click switches", () => language() === "pl" && !!one(".first-language .title")?.textContent.includes("Wybierz język"));
  await picture("14-first-language");
  click('.first-language [lang="en"]', "English");
  await until("and back", () => language() === "en");
  click('[data-do="keep-language"]', "OK");
  await until("the question is gone", () => !one(".first-language"));
  press("?");
  flush();
  await picture("14-shortcuts");
  close();
  for (const code of ["pl"]) {
    await chooseLanguage(code);
    press("2");
    flush();
    await sleep(200);
    expect(`${code} has every text`, language() === code && !document.body.textContent.includes("⟦"));
    await picture(`14-${code}-sources`);
    press("7");
    flush();
    await picture(`14-${code}-settings`);
    press("Escape");
  }
  await changeSettings({ lightTheme: true });
  await chooseLanguage("en");
  await picture("15-light");
  await changeSettings({ lightTheme: false });
}

async function afterTheRestart(report: Record<string, unknown>, left: string) {
  await until("USDB connects by itself", () => !!usdb()?.connected && !usdb()!.syncing, 30_000);
  await until("its songs are there", () => rows().length === 28_044);
  const was = JSON.parse(left);
  report.left = was;
  // Between songs the TV loads the first of the queue by itself: it is on stage, and the rest is the queue
  await until("the TV loads the first of the queue by itself", () => stage().state === "Loaded", 20_000);
  expect("it is the first of the queue that was left", stage().song?.id === was.queue[0]?.[0]);
  const now = JSON.parse(kept());
  now.queue = [was.queue[0], ...now.queue];
  expect("everything else is as it was left", JSON.stringify(now) === left);
  if (JSON.stringify(now) !== left) report.now = now;
  expect("guests are from before", !!party().requests[0]?.guest.fromBefore && !!queue().find((entry) => entry.guest)?.guest!.fromBefore);
  await picture("20-restarted");

  // A long evening: a queue of 200, drawn and moved
  const start = performance.now();
  const ids = Array.from({ length: Math.min(rowCount(), 180) }, (_, row) => songAt(row)!.id);
  for (const id of ids) await commands.enqueue(id, null);
  report.enqueue180Ms = round(performance.now() - start);
  await until("a long queue is there", () => queue().length >= 200 && all(".party-entries .party-entry").length === queue().length);
  const moves: number[] = [];
  for (let i = 0; i < 10; i++) {
    const last = queue().at(-1)!;
    const start = performance.now();
    await commands.moveInQueue(last.id, 0);
    await until("the last is the next one", () => queue()[0]!.id === last.id);
    moves.push(performance.now() - start);
  }
  report.moveInALongQueueMs = summary(moves);
  click('[data-do="clear"]');
  await until("the queue is cleared", () => queue().length === 0);

  press("7");
  flush();
  click('[data-do="take-over"]');
  await until("Ultrastar DJ's settings come at the next start", () => !!one(".popover")?.textContent.includes("from the next start on"));
  one(".popover .body")!.scrollTop = 9999;
  await picture("21-take-over");
  press("Escape");

  press("2");
  flush();
  click('[role="switch"][aria-label="USDB"]');
  await until("switched off, its songs leave the library", () => usdb()?.enabled === false && rows().length === 41);
  click('[role="switch"][aria-label="USDB"]');
  await until("and come back", () => usdb()?.enabled === true && rows().length === 28_044);
  click('[data-do="disconnect"]');
  await until("disconnected, the form is there again", () => !usdb()!.hasLogin && !!one(".login") && rows().length === 41);
  await picture("22-disconnected");
  if (problems.length === 0) await commands.saveEditorSetting(LEFT, "");
}
