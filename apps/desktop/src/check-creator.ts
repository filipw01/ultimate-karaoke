/**
 * The Creator's self-check, with tools/fake-engine in the engine's place and the songs of tools/creator-songs.py: twenty
 * songs are dropped on the window, watched, fail at every step, and are retried from the dialog. `real`: one song with
 * the real engine, from the file to the draft in the library.
 */

import { emit } from "@tauri-apps/api/event";
import { flush } from "solid-js";
import { chooseLanguage, setView, toasts, words } from "./app-state";
import { commands } from "./bindings";
import { all, checkThemes, click, expect, fill, one, picture, press, problems, round, sleep, until } from "./check-tools";
import { editorSteps, everySong, importAll, restoreAll } from "./check-editor";
import { client, engine } from "./creator/engine";
import { got, wanted } from "./creator/fetching";
import { STEPS } from "./creator/jobs";
import { lookAtFolder, setImportOpen } from "./creator/import-projects";
import { adding, browse, browsing, editing, jobs, jobsOf, queue, setFixing } from "./creator/state";
import { pendingRows, result, rowCount, rows, scanning, sources } from "./library/state";
import { language, t } from "./texts";

const workshopButton = (text:string) => all(".ukc-page .ukc-pill").find(b=>b.textContent===text);
const add = () => click(workshopButton(t("add.title")) ?? one<HTMLElement>('[data-do="add"]') ?? undefined,"add songs");
const beside = (folder: string) => `${sources()[0]!.path}/../${folder}`;
const drop = (path: string) => emit("tauri://drag-drop", { paths: [path], position: { x: 600, y: 400 } });
/** Two songs may have one name: the one that needs something first. */
const jobNamed = (part: string) =>
  jobs().filter((job) => job.name.includes(part)).toSorted((a, b) => Number(b.state === "attention") - Number(a.state === "attention"))[0];
const rowNamed = (part: string) => all(".song-row").find((row) => row.style.display !== "none" && row.textContent.includes(part));
const atWork = () => jobsOf("queued").length + jobsOf("running").length;

async function choose(setting: string, label: string) {
  click(`:is(dialog, .fix-songs) [data-setting="${setting}"] .dropdown > button`);
  const option = all(':is(dialog, .fix-songs) .list [role="option"]').find((o) => o.textContent.includes(label));
  click(option, `${setting}: ${label}`);
  await sleep(30);
}

/** What a list offers, without choosing. */
async function offered(setting: string): Promise<string[]> {
  const list = `:is(dialog, .fix-songs) [data-setting="${setting}"] .dropdown > button`;
  click(list);
  const texts = all(':is(dialog, .fix-songs) .list [role="option"]').map((option) => option.textContent);
  click(list);
  await sleep(30);
  return texts;
}

/** The steps it says run again, when the engine has answered for what is set now. */
async function promised(): Promise<string[]> {
  await sleep(500);
  return all(":is(dialog, .fix-songs) .rerun [data-step]").map((chip) => chip.dataset.step!);
}

export async function creatorSteps(report: Record<string, unknown>, part: string) {
  await until("songs are there", () => sources().length > 0 && !scanning(), 60_000);
  await chooseLanguage("en");
  setView("workshop");
  flush();
  const start = performance.now();
  await until("entering the Creator starts the engine", () => engine()?.state === "Ready", 90_000);
  report.engineStartMs = round(performance.now() - start);
  // The app comes up and its engine starts, nothing more (an installed copy: tools/install-local.sh)
  if (part === "engine") return;
  if (part === "real") return await oneRealSong(report);
  if (part === "editor") return await editorSteps(report);
  if (part === "download") return await oneDownload(report);
  if (part === "editor-restore") return await restoreAll(report);
  if (part === "editor-import") await importAll(beside("other-data"), report);
  if (part.startsWith("editor-")) return await everySong(report, part === "editor-edit");

  await firstUse();
  await addTwenty(report);
  await watch(report);
  await fixAll(report);
  await declined();
  browse(false);
  await importsProjects(report);
  await editorOpens();
  await ownFiles();
  await creatorSettings(report);
  await engineDies(report);

  // --- The rest of the languages, on the fullest screens ---
  add();
  for (const code of ["pl"]) {
    await chooseLanguage(code);
    flush();
    expect(`${code} has every text`, language() === code && !document.body.textContent.includes("⟦"));
    await picture(`9-add-${code}`);
  }
  one("dialog")!.dispatchEvent(new Event("cancel", { cancelable: true }));
  await chooseLanguage("en");
  click(workshopButton(t("creator.clear")), "Clear");
  await until("the finished songs leave the queue", () => queue().items.length === 0);
  expect("and stay in the library", rows().filter((song) => song.creatorSession).length >= 22);
  await idle(report);
  click('[data-do="stop-engine"]');
  await until("the engine stops", () => engine()?.state === "Stopped");
}

/** The real engine and the network: a YouTube search asks for its tools, they come, and the search goes on. Once. */
async function oneDownload(report: Record<string, unknown>) {
  await sleep(2500);
  if (one(".setup")) click('[data-do="later"]');
  flush();
  add();
  await until("the dialog for new songs opens", () => !!one("dialog.add-songs"));
  fill(one("dialog input.wide"), "ABBA Chiquitita", "search");
  click(all("dialog .setting .button").find((b) => b.textContent.includes("YouTube")), "Search YouTube");
  await until("the engine asks before it downloads", () => !!one("dialog.offer"), 30_000);
  report.asked = all("dialog.offer li").map((part) => part.textContent);
  await picture("d1-asked");
  await sleep(3000);
  expect("nothing comes without a yes", wanted().length === 0 && !one("[data-fetching], [data-state=\"coming\"]"));
  const start = performance.now();
  click('[data-do="accept"]');
  const seen = new Set<string>();
  while (one("dialog.offer") && performance.now() - start < 180_000) {
    const now = one("dialog.offer [data-state=\"coming\"] .uke-part-size")?.textContent;
    if (now && !seen.has(now) && seen.add(now).size === 4) await picture("d2-coming");
    await sleep(100);
  }
  report.downloadMs = round(performance.now() - start);
  report.progress = [...seen];
  await until("the search goes on by itself", () => all(".ukc-videos li").length > 0, 60_000);
  report.searchMs = round(performance.now() - start);
  report.got = [...got()];
  report.found = all(".ukc-videos li").length;
  await picture("d3-found");
  one("dialog")!.dispatchEvent(new Event("cancel", { cancelable: true }));
}

/** Started with `--engine-idle-seconds 6`: an engine nobody needs is not left running with its gigabytes. */
async function idle(report: Record<string, unknown>) {
  await sleep(9000);
  expect("in the Creator it stays", engine()?.state === "Ready");
  setView("songs");
  flush();
  const start = performance.now();
  await until("on the host's side it is stopped", () => engine()?.state === "Stopped", 25_000);
  report.idleStoppedMs = round(performance.now() - start);
  const back = performance.now();
  setView("workshop");
  flush();
  await until("the Creator starts it again", () => engine()?.state === "Ready", 20_000);
  report.startedAgainMs = round(performance.now() - back);
  setView("songs");
  flush();
  await commands.checkSinging(true);
  expect("singing begins: an idle engine is gone at once", engine()?.state === "Stopped");
  await commands.checkSinging(false);
  setView("workshop");
  flush();
  await until("and it comes again", () => engine()?.state === "Ready", 20_000);
}

/** The models that are missing, with their licences, before anything is loaded. */
async function firstUse() {
  await until("the first use shows what is missing", () => !!one(".setup"));
  await sleep(300);
  const part = (name: string) => one(`.setup [data-download="${name}"]`)?.textContent ?? "";
  expect("licences are shown before the download", part("aligner").includes("CC BY-NC 4.0") && part("notes").includes("CC BY-NC-SA 4.0"));
  expect("non-commercial use is said", all(".setup .uke-part-limit").length === 2);
  await picture("1-setup");
  click('[data-do="download"]');
  await until("the download shows its progress", () => !!one(".setup [role=\"progressbar\"]"));
  await picture("1-setup-downloading");
  await until("everything is there", () => all(".setup [data-state=\"there\"]").length === 7, 20_000);
  click('[data-do="later"]');
  expect("then the Workshop is there", !one(".setup") && !!one(".ukc-page"));
  await picture("2-empty");
}

async function addTwenty(report: Record<string, unknown>) {
  const before = result()!.order.length;
  await drop(beside("new-songs"));
  await until("songs dropped on the window are in the dialog", () => all("dialog .entry").length === 20);
  await picture("3-dropped");
  const search = one<HTMLInputElement>("dialog input.wide");
  fill(search, "https://youtu.be/fakeVideo01 and https://www.youtube.com/watch?v=failVideo01&t=3", "links");
  await until("a link needs the YouTube tools: that is asked first", () => /yt-dlp.*MB/.test(one("dialog.offer")?.textContent ?? ""), 10_000);
  await picture("3-offer");
  click('[data-do="accept"]');
  await until("with a yes they come", () => !one("dialog.offer"), 15_000);
  await until("two pasted links are two songs", () => all("dialog .entry").length === 22 && all("dialog .entry input").length === 4, 20_000);
  fill(search, "finished again", "search");
  await sleep(50);
  click(".hits button", "a library song");
  expect("a library song can be made again", all("dialog .entry").length === 23);
  expect("a finished chart is not replaced without a yes", one<HTMLButtonElement>('[data-do="queue"]')!.disabled);
  fill(search, "invented", "search");
  press("Enter");
  click(all("dialog .setting .button").find((b) => b.textContent.includes("YouTube")), "Search YouTube");
  await until("YouTube is searched", () => all(".ukc-videos li").length > 0, 10_000);
  const body = one("dialog.add-songs .body")!;
  expect("nothing is wider than the window", body.scrollWidth <= body.clientWidth);
  await picture("3-youtube");
  click(all('dialog [role="switch"]').at(0), "replace finished charts");
  await choose("add.language", "English");
  one("dialog details > summary")!.click();
  await sleep(100);
  await picture("3-advanced");
  click('[data-do="queue"]');
  expect("the dialog closes at once", !one("dialog"));
  const asked = performance.now();
  await until("23 songs are queued", () => jobs().length === 23 && !adding(), 30_000);
  report.queuedMs = round(performance.now() - asked);
  expect("songs without a folder have rows", pendingRows().length > 10 && result()!.order.length >= before);
}

async function watch(report: Record<string, unknown>) {
  await until("a song is worked on", () => jobsOf("running").length === 1);
  await picture("4-working");
  for (const code of ["pl", "en"]) {
    await chooseLanguage(code);
    await until("Workshop is processing", () => jobsOf("running").length === 1);
    await picture("working-" + code);
  }
  click(workshopButton(t(queue().paused ? "creator.continue" : "creator.pause")), "pause or resume");
  await until("the queue is paused", () => queue().paused && jobsOf("running").length === 0, 10_000);
  const left = atWork();
  await sleep(1200);
  expect("nothing goes on while it is paused", atWork() === left);
  await picture("4-paused");
  await chooseLanguage("pl");
  await picture("workshop-pl");
  await chooseLanguage("en");
  await picture("workshop-en");
  await checkThemes("workshop",".ukc-page");
  click(workshopButton(t(queue().paused ? "creator.continue" : "creator.pause")), "pause or resume");
  await until("it goes on", () => !queue().paused && jobsOf("running").length === 1);

  await commands.checkSinging(true);
  await until("singing pauses the queue", () => engine()?.makesRoom === true && queue().paused && jobsOf("running").length === 0, 10_000);
  await picture("4-singing");
  await commands.checkSinging(false);
  await until("after the song it goes on", () => engine()?.makesRoom === false && !queue().paused && jobsOf("running").length === 1);

  const waiting = jobNamed("Invented 12")!;
  click(all('[data-jobs="queued"] [data-job]').find((e) => e.textContent.includes(waiting.name))?.querySelector<HTMLElement>("button:last-child") ?? undefined, "take out of the queue");
  await until("a waiting song can be taken out", () => !jobs().some((job) => job.item.id === waiting.item.id));
  report.removed = waiting.name;

  click('[data-do="table"]');
  await until("list filters",()=>!!one(".ukp-edit"));
  click('[data-shown="queue"]');
  await sleep(300);
  expect(`“In queue” shows only such songs: ${rowCount()} / ${atWork()}`, Math.abs(rowCount() - atWork()) <= 1);
  click('[data-shown="all"]');
  const seen = new Set<string>();
  const end = performance.now() + 70_000;
  while (atWork() && performance.now() < end) {
    for (const job of jobsOf("running")) if (job.step) seen.add(job.step);
    await sleep(40);
  }
  expect("everything is done or failed", atWork() === 0);
  report.stepsSeen = STEPS.filter((step) => seen.has(step));
  const attention = jobsOf("attention").filter((job) => job.reason !== undefined);
  report.attention = attention.map((job) => `${job.name}: ${job.step}, ${job.reason}, ${job.error}`);
  for (const step of STEPS.slice(1)) expect(`it failed at ${step}`, jobNamed(`fails at ${step}`)?.step === step);
  expect("the download failed", attention.some((job) => job.step === "download" && job.reason === "download"));
  expect("the song without names says so", jobNamed("nameless")?.reason === "names");
  expect(`9 songs need attention: ${attention.length}`, attention.length === 9);
  // The songs' table, as "Edit" on the workshop opens it: the pictures show what is filtered
  browse(true);
  const onScreen = (el: HTMLElement | null) => !!el?.offsetParent && el.getBoundingClientRect().top >= 0 && el.getBoundingClientRect().bottom <= innerHeight;
  await until("the songs' table is on screen", () => browsing() && onScreen(one('[data-shown="attention"]')) && onScreen(one(".song-row")));
  click('[data-shown="attention"]');
  await sleep(400);
  expect(`the table shows those 9: ${rowCount()}`, rowCount() === 9 && all(".song-row").filter((row) => row.style.display !== "none").length === 9);
  await picture("5-attention");
}

type Fix = { name: string; from: string; set?: () => Promise<void> };

async function fixAll(report: Record<string, unknown>) {
  const plans: Record<string, string[]> = {};
  const fixes: Fix[] = [
    {
      name: "fails at separate", from: "separate",
      set: async () => {
        expect("nothing is downloaded for it as it is", !one('.fix-songs .downloads')?.textContent.includes("RoFormer"));
        await choose("separate.engine", "RoFormer");
        expect("with 8 GB it says how much that takes", !!one(".fix-songs [data-memory]")?.textContent.includes("9.4 GB"));
        await until("what it downloads is said first, with its licence", () => /RoFormer.*MB.*MIT/.test(one(".fix-songs .downloads")?.textContent ?? ""), 5000);
        expect("only that", all(".fix-songs .downloads li").length === 1);
        expect("the button is the yes to it", !!one('[data-do="retry"]')?.textContent.includes("464 MB"));
      },
    },
    {
      name: "fails at lyrics", from: "lyrics",
      set: async () => {
        await choose("lyrics.source", "My own text");
        expect("without a text it cannot be queued", one<HTMLButtonElement>('[data-do="retry"]')!.disabled);
        fill(one(".fix-songs textarea"), "Wonderful invented melody\nEverybody sings together", "lyrics");
        click(all(".fix-songs .lyrics-text .button").at(0), "Split into syllables");
        await until("the engine splits the lyrics", () => (one<HTMLTextAreaElement>(".fix-songs textarea")?.value ?? "").includes("-"));
        await picture("6-lyrics");
      },
    },
    {
      name: "fails at align", from: "lyrics",
      set: async () => {
        expect("a new song has no chart to take the lyrics from", !(await offered("lyrics.source")).some((text) => text.includes("chart")));
        await choose("lyrics.source", "Whisper");
        await choose("lyrics.passage_seconds", "At most 8 s");
        await sleep(500);
        expect("Whisper is there, and its words need no times", !one(".fix-songs .downloads"));
      },
    },
    { name: "fails at notes", from: "notes", set: () => choose("notes.engine", "FCPE") },
    { name: "fails at write", from: "write" },
    {
      name: "nameless", from: "lyrics",
      set: async () => {
        fill(one('.fix-songs [data-name="artist"]'), "Named", "artist");
        fill(one('.fix-songs [data-name="title"]'), "Later", "title");
      },
    },
    {
      name: jobs().find((job) => job.reason === "download")?.name ?? "", from: "download",
      set: async () => fill(one('.fix-songs [data-name="link"]'), "https://youtu.be/fakeVideo02", "another link"),
    },
  ];
  for (const { name, from, set } of fixes) {
    const job = jobNamed(name);
    if (!job) {
      problems.push(`not there: ${name}`);
      continue;
    }
    rowNamed(job.name.split(" – ").at(-1)!)?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    flush();
    await until(`a double-click opens the fix of ${name}`, () => !!one(".fix-songs"), 2000);
    expect(`${name}: eight steps, the failed one marked`, all(".fix-songs .steps li").length === 8 && one(".fix-songs .steps .failed")?.dataset.step === job.step);
    await set?.();
    const plan = await promised();
    plans[name] = plan;
    expect(`${name}: runs again from ${from}: ${plan}`, plan[0] === from && plan.at(-1) === "write");
    await picture(`6-fix-${from}${name === "nameless" ? "-names" : ""}`);
    click('[data-do="retry"]', `queue ${name} again`);
    await until(`${name} is queued again`, () => !one(".fix-songs"), 5000);
    if (from === "separate") {
      await until("its download shows its progress", () => !!one('[data-fetching="roformer"]'), 3000);
      await picture("6-downloading");
      const card = one("[data-fetching]");
      expect("it stays in its card", !!card && card.scrollWidth <= card.clientWidth);
    }
    const again = jobs().find((j) => j.item.id === job.item.id)!;
    expect(`${name}: the engine does what was promised: ${again.item.rerun}`, !again.item.rerun || again.item.rerun.every((step) => plan.includes(step)));
  }
  // The last two together
  const [tempo, pitch] = [rowNamed("fails at tempo"), rowNamed("fails at pitch")];
  tempo?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  flush();
  pitch?.dispatchEvent(new MouseEvent("click", { bubbles: true, ctrlKey: true }));
  flush();
  expect("two songs are chosen", all(".song-row.selected").length === 2);
  click('[data-do="fix"]');
  plans["tempo and pitch"] = await promised();
  expect("the plan is for both", one(".fix-songs .rerun")!.textContent.includes("2"));
  await picture("7-fix-two");
  click('[data-do="retry"]');
  await until("both are queued again", () => !one(".fix-songs"), 5000);
  report.plans = plans;

  click('[data-shown="all"]');
  await until("every song gets ready", () => jobs().length > 0 && jobs().every((job) => job.state === "done"), 60_000);
  const separated = jobNamed("fails at separate")?.item.steps.find((step) => step.step === "separate")?.settings as Record<string, unknown> | undefined;
  expect("the song that waited for RoFormer was made with it", separated?.engine === "roformer" && got().has("roformer"));
  click('[data-do="workshop"]');
  const looks = all('[data-jobs="done"] .ukc-detail').map(line=>line.textContent);
  click('[data-do="table"]');
  report.looks = looks;
  expect("lyrics of another song are told", looks.some((text) => text.includes("Song that works (Live)")));
  expect("and lines the engine was unsure about, not every one", looks.some((text) => /Lines to check: 2$/.test(text)));
  click('[data-shown="look"]');
  await until("a filter of their own", () => result()!.order.length === 2 && rowCount() === 2, 5000);
  await picture("8-needs-a-look");
  const heard = jobNamed("fails at align")?.item.steps.find((step) => step.step === "lyrics")?.settings as Record<string, unknown> | undefined;
  expect("Whisper's lines are short", heard?.source === "whisper" && heard.passage_seconds === 8);
  report.notReady = jobs().filter((job) => job.state !== "done").map((job) => `${job.name}: ${job.error}`);
  expect("the finished song was made again, as a draft", rows().find((song) => song.title === "Finished Again")?.isDraft === true);
  await until("every song is in the library by itself", () => jobs().every((job) => job.song) && pendingRows().length === 0, 15_000);
  report.notInLibrary = jobs().filter((job) => !job.song).map((job) => [job.name, job.item.song_path]);
  click('[data-shown="drafts"]');
  await until("the new songs are drafts", () => result()!.order.length === result()!.drafts && result()!.drafts >= 22, 5000);
  report.drafts = result()!.drafts;
  await picture("8-drafts");
  click('[data-shown="all"]');
}

/** A download that is stopped: the song waits for somebody, and can do without it. */
async function declined() {
  const { id } = jobNamed("Invented 01")!.item;
  const job = () => jobs().find((other) => other.item.id === id);
  setFixing([id]);
  await until("a draft can be made otherwise", () => !!one(".fix-songs"));
  await choose("lyrics.source", "Whisper");
  await choose("lyrics.model", "Best");
  await until("the larger model is a download", () => !!one('.fix-songs [data-download="whisper-large-v3"]'), 5000);
  click('[data-do="retry"]');
  await until("it comes", () => !!one('[data-fetching="whisper-large-v3"]'), 3000);
  click("[data-fetching] .icon-button");
  await until("stopped: the song needs somebody", () => job()?.state === "attention" && job()?.reason === "missing", 10_000);
  expect("nothing is fetched", wanted().length === 0);
  await picture("8-declined");
  setFixing([id]);
  await until("it says what it needs", () => !!one(".fix-songs [data-download]"), 5000);
  await picture("8-fix-missing");
  await choose("lyrics.model", "Balanced");
  await until("the model that is there needs nothing", () => !one(".fix-songs .downloads"), 5000);
  click('[data-do="retry"]');
  await until("and the song gets ready", () => job()?.state === "done", 20_000);
}

/** Projects from another data folder, an invented one. */
async function importsProjects(report: Record<string, unknown>) {
  setImportOpen(true);
  await until("the import opens", () => !!one("dialog.import"));
  await lookAtFolder(beside("other-data"));
  await until("the projects are listed", () => all("dialog [data-project]").length === 3, 10_000);
  const box = (id: string) => one<HTMLInputElement>(`[data-project="${id}"] input`)!;
  expect("the finished one is chosen, the others are not", box("0ld00001").checked && !box("0ld00002").checked && box("0ld00003").disabled);
  click('[data-project="0ld00002"] input');
  await until("it says what that takes", () => /KB|MB/.test(one("dialog [data-room]")?.textContent ?? ""), 5000);
  await picture("8-import");
  click('[data-do="import"]');
  await until("both are copied", () => all("dialog.import input:checked:disabled").length === 2 && !one("dialog.import .foot .small"), 20_000);
  await picture("8-imported");
  one("dialog")!.dispatchEvent(new Event("cancel", { cancelable: true }));
  const inLibrary = (title: string) => rows().find((song) => song.artist === "Other Data" && song.title === title);
  await until("the one that was never saved is in the library", () => inLibrary("Never Saved")?.creatorSession === "0ld00001", 20_000);
  await until("the one left halfway was finished", () => jobNamed("Left Halfway")?.state === "done" && !!inLibrary("Left Halfway"), 30_000);
  const steps = jobNamed("Left Halfway")!.item.steps;
  report.imported = steps.map((step) => `${step.step}: ${step.reused ? "kept" : step.state}`);
  expect("its separated voice was kept", steps.find((step) => step.step === "separate")?.seconds === null);
}

async function editorOpens() {
  rowNamed("Song that works")?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
  await until("a draft opens in the editor", () => !!one(".uk-editor canvas"), 10_000);
  await picture("8-editor");
  await chooseLanguage("pl");
  await picture("editor-pl");
  await chooseLanguage("en");
  await picture("editor-en");
  await checkThemes("editor",".uk-editor");
  click(".uke-toolbar button");
  await until("and closes again", () => editing() === undefined && !one(".editor"), 10_000);
  rowNamed("Library 1")?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
  await until("a song of another maker opens too", () => !!one(".uk-editor canvas"), 10_000);
  for (const code of ["pl", "en"]) {
    await chooseLanguage(code);
    await picture("editor-duet-" + code);
  }
  click(".uke-toolbar button");
  await until("the table is back", () => !one(".editor"), 10_000);
}

/** One second of silence, as a file somebody chooses. */
function silence(name: string): File {
  const rate = 8000;
  const bytes = new DataView(new ArrayBuffer(44 + rate * 2));
  const text = (at: number, words: string) => [...words].forEach((letter, i) => bytes.setUint8(at + i, letter.charCodeAt(0)));
  text(0, "RIFF");
  bytes.setUint32(4, 36 + rate * 2, true);
  text(8, "WAVEfmt ");
  bytes.setUint32(16, 16, true);
  bytes.setUint16(20, 1, true);
  bytes.setUint16(22, 1, true);
  bytes.setUint32(24, rate, true);
  bytes.setUint32(28, rate * 2, true);
  bytes.setUint16(32, 2, true);
  bytes.setUint16(34, 16, true);
  text(36, "data");
  bytes.setUint32(40, rate * 2, true);
  return new File([bytes.buffer], name, { type: "audio/wav" });
}

/** Gives a file to the part of the window with this name. */
function give(part: number, file: File) {
  const field = all<HTMLInputElement>('.ukc-slot input[type="file"]')[part];
  expect(`a file can be chosen: ${file.name}`, !!field);
  if (!field) return;
  const chosen = new DataTransfer();
  chosen.items.add(file);
  field.files = chosen.files;
  field.dispatchEvent(new Event("change", { bubbles: true }));
  flush();
}

async function startOwn() {
  add();
  await until("the dialog for new songs opens", () => !!one("dialog.add-songs"));
  click('[data-do="own-files"]');
  await until("the window for own files takes its place", () => !!one("dialog.ukc-start") && !one("dialog.add-songs"));
}

async function closeEditor() {
  click(".uke-toolbar button");
  await until("the editor closes", () => editing() === undefined && !one(".editor"), 10_000);
}

/** A chart with its audio; own audio whose words nobody finds, first with another version of the lyrics, then by hand. */
async function ownFiles() {
  await startOwn();
  await picture("8-own-files");
  const chart = "#ARTIST:Own Files\n#TITLE:From A Chart\n#LANGUAGE:English\n#MP3:x.wav\n#BPM:240\n#GAP:100\n: 0 4 5 One \n: 6 4 7 two\nE\n";
  give(0, new File([chart], "chart.txt", { type: "text/plain" }));
  await until("the chart is read", () => !!one(".ukc-slot.filled")?.textContent.includes("Own Files – From A Chart"));
  give(0, silence("mix.wav"));
  await picture("8-own-chart");
  click('[data-do="chart"]');
  await until("the chart is open in the editor", () => !!one(".uk-editor canvas") && !one("dialog.ukc-start"), 20_000);
  await picture("8-own-editor");
  await closeEditor();
  const inLibrary = (title: string) => rows().find((song) => song.artist === "Own Files" && song.title === title);
  await until("the song from a chart is in the library", () => !!inLibrary("From A Chart"), 15_000);

  await startOwn();
  give(1, silence("mix.wav"));
  const name = "A song that fails at lyrics";
  fill(all("dialog.ukc-start .ukc-names input").at(0), "Own Files", "artist");
  fill(all("dialog.ukc-start .ukc-names input").at(1), name, "title");
  await picture("8-own-audio");
  click('[data-do="make"]');
  await until("it is queued", () => !one("dialog.ukc-start"), 15_000);
  const job = () => jobs().find((other) => other.item.artist === "Own Files" && other.item.title === name);
  await until("nobody finds its words", () => job()?.state === "attention" && job()?.reason === "no_lyrics", 20_000);

  setFixing([job()!.item.id]);
  await until("the fix offers LRCLIB", () => !!one('.fix-songs [data-do="lrclib"]'));
  click('[data-do="lrclib"]');
  await until("the versions are listed", () => all(".ukc-version").length === 2, 10_000);
  click(all(".ukc-version input").at(1), "the second version");
  await picture("8-lrclib");
  click(".ukc-dialog.ukc-wide .button.go");
  await until("its words are in the fix", () => !!one<HTMLTextAreaElement>(".fix-songs textarea")?.value.includes("the long one") && !one(".ukc-versions"), 5000);
  await picture("8-fix-lrclib");
  click('[data-do="by-hand"]');
  await until("by hand: the editor opens with an empty chart", () => !!one(".uk-editor canvas") && !one(".fix-songs"), 15_000);
  await picture("8-by-hand");
  await closeEditor();
  await until("and it is a song in the library", () => !!inLibrary(name), 15_000);
  expect("it needs nobody any more", !job());
}

/** The engine's own settings. Nothing is deleted here. */
async function creatorSettings(report: Record<string, unknown>) {
  click('[data-do="workshop"]');
  setView("settings");
  const nav=()=>all(".uks-settings nav button");
  await until("the Creator has a part in the settings", () => nav().length===11);
  click(nav()[5],"Online");
  const form=()=>all('.uks-pane input[type="password"]').at(-1)?.parentElement;
  const sign=(password:string)=>{
    const fields=form()?.querySelectorAll("input");
    fill(fields?.[0],"somebody","the USDB name");
    fill(fields?.[1],password,"the USDB password");
    click(form()?.querySelector("button")??undefined,"engine login");
  };
  const last=toasts().at(-1)?.id;
  sign("wrong");
  await until("a wrong password is told",()=>!!toasts().length && last!==toasts().at(-1)?.id,5000);
  sign("invented");
  const action=(name:string)=>all(".uks-pane button").find(b=>b.textContent===name);
  await until("the right one signs in",()=>!!action(t("room.signOut")),5000);
  await picture("8-creator-settings");
  click(action(t("room.signOut")),"sign out");
  await until("and out again",()=>all('.uks-pane input[type="password"]').length===2,5000);
  click(nav()[7],"Making songs");
  click(action(t("room.storage")),"storage");
  await until("the projects are listed", () => all('[data-of="projects"] > li').length > 20, 15_000);
  report.stored = all('[data-of="projects"] > li').length;
  await picture("8-storage");
  one("dialog.ukc-dialog")!.dispatchEvent(new Event("cancel", { cancelable: true }));
  await until("the storage closes", () => !one("dialog"));
  setView("workshop");
  flush();
}

async function engineDies(report: Record<string, unknown>) {
  await drop(beside("last-song"));
  await until("the last song is in the dialog", () => all("dialog .entry").length === 1);
  // This time with settings of their own, for a file and for a link
  fill(one("dialog input.wide"), "https://youtu.be/failVideo01", "a link that fails");
  await until("the link is read", () => all("dialog .entry input").length === 2, 10_000);
  fill(all("dialog .entry input")[1], "From a file", "its title");
  one("dialog details > summary")!.click();
  await choose("separate.engine", "RoFormer");
  await choose("add.second_language", "Polish");
  click('[data-do="queue"]');
  await until("it is worked on", () => jobNamed("engine dies")?.state === "running", 10_000);
  await until("the engine dies in the middle", () => engine()?.state === "Failed", 20_000);
  expect("its song waits, it is not shown as running", jobNamed("engine dies")?.state === "queued");
  expect("nobody is asked any more", client() === undefined);
  await picture("8-engine-died");
  report.engineDied = engine()?.error?.length;
  const again = one('[data-do="start-engine"]')?.getBoundingClientRect();
  expect("the button that starts it again is in view", !!again && again.right <= innerWidth && again.bottom <= innerHeight && again.width > 0);
  click('[data-do="start-engine"]');
  await until("the engine starts again", () => engine()?.state === "Ready", 30_000);
  await until("and finishes the song", () => jobNamed("engine dies")?.state === "done", 30_000);
  await until("which is in the library", () => !!jobNamed("engine dies")?.song, 10_000);
  const [song, video] = [jobNamed("engine dies")!, jobNamed("From a file")!];
  const settings = (step: string) => song.item.steps.find((s) => s.step === step)?.settings as Record<string, unknown>;
  expect("it was made with its own settings", settings("separate").engine === "roformer" && settings("lyrics").language2 === "pl");

  await until("the link failed again", () => jobNamed("From a file")?.reason === "download", 15_000);
  click('[data-jobs="attention"] [data-do="fix"]', "fix the download");
  await until("the fix is open", () => !!one(".fix-songs"));
  await drop(beside("new-songs/nameless.wav"));
  await until("a dropped file takes the download's place", () => !!one(".fix-songs .entry"));
  expect("everything after the download runs again", (await promised()).join() === STEPS.slice(1).join());
  click('[data-do="retry"]');
  await until("the song is made from the file", () => jobs().find((job) => job.item.id === video.item.id)?.state === "done", 30_000);
  report.messages = toasts().map((toast) => `${words(toast.title)} ${words(toast.detail)}`);
}

/** Minutes of work: the models are the real ones. */
async function oneRealSong(report: Record<string, unknown>) {
  await sleep(2000);
  await picture("r1-start");
  if (one(".setup")) {
    report.setup = one(".setup")!.textContent;
    press("Escape");
    flush();
  }
  await drop(beside("new-songs"));
  await until("the song is in the dialog", () => all("dialog .entry").length === 1);
  await choose("add.language", "Polish");
  await picture("r2-dialog");
  click('[data-do="queue"]');
  const start = performance.now();
  await until("it is queued", () => jobs().length === 1, 60_000);
  const times: Record<string, number> = {};
  let pictured = "";
  while (jobs()[0]?.state !== "done" && engine()?.state !== "Failed") {
    if (jobs()[0]?.state === "attention") {
      // Not every song is on LRCLIB. Then as a person would: let Whisper listen, once
      if (report.fixed || jobs()[0]?.reason !== "no_lyrics") break;
      report.fixed = jobs()[0]?.error;
      click('[data-jobs="attention"] [data-do="fix"]', "fix");
      await until("the fix is open", () => !!one(".fix-songs"));
      await choose("lyrics.source", "Whisper");
      report.promised = await promised();
      await picture("r3-fix");
      click('[data-do="retry"]');
      await until("it is queued again", () => !one(".fix-songs"), 10_000);
      continue;
    }
    const step = jobs()[0]?.step;
    if (step) times[step] ??= round((performance.now() - start) / 1000);
    if (step && step !== pictured) await picture(`r3-${(pictured = step)}`);
    await sleep(500);
  }
  report.firstSeenSec = times;
  report.seconds = round((performance.now() - start) / 1000);
  report.item = jobs()[0]?.item;
  expect(`the song is ready: ${jobs()[0]?.error ?? engine()?.error ?? ""}`, jobs()[0]?.state === "done");
  await until("the draft is in the library by itself", () => jobs()[0]?.song?.isDraft === true, 120_000);
  report.song = jobs()[0]?.song;
  await picture("r4-ready");
  if (!jobs()[0]?.song) return;
  rowNamed(jobs()[0]!.song!.title)?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
  await until("the draft opens", () => !!one(".uk-editor canvas"), 30_000);
  await picture("r5-open");
}
