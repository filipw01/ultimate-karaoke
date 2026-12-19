/** Two launches on one private folder, with evening-songs.py and the local fake USDB. */
import { changeSettings, chooseLanguage, setView, settings } from "./app-state";
import { commands } from "./bindings";
import { all, click, expect, picture, press, round, summary, until } from "./check-tools";
import { changeQuery, result, rows, scanning, songAt } from "./library/state";
import { party, usdb } from "./party/state";

const LEFT = "check-evening";
const queue = () => party().queue;
const titles = () => queue().map((entry) => entry.song.title);
const catalog = () => all(".uks-songs .records [role=row]");
const entries = () => all(".uks-songs aside .book-who");

async function addTwenty() {
  const started = performance.now();
  for (let n = 1; n <= 20; n++) {
    const title = n === 4 ? "Duet number 1" : "Party song " + String(n).padStart(2, "0");
    await changeQuery({ search: title });
    await until(title, () => songAt(0)?.title === title && catalog().length > 0);
    press("q");
    await until("choose singers", () => !!document.querySelector(".uks-songs dialog footer .go"));
    click(".uks-songs dialog footer .go");
    await until("queued " + title, () => queue().length === n && entries().length === n);
  }
  await changeQuery({ search: "" });
  return round(performance.now() - started);
}

async function library(report: Record<string, unknown>) {
  expect("bad login refused", !(await commands.connectUsdb("host", "wrong")));
  expect("no login saved", !usdb()?.hasLogin);
  const started = performance.now();
  expect("fake server accepts the login", await commands.connectUsdb("host", "sesame"));
  await until("first sync", () => rows().length === 28041 && result()?.total === 28041, 120000);
  report.firstSyncMs = round(performance.now() - started);
  await commands.syncUsdb(false);
  await until("three new songs", () => rows().length === 28044 && rows().some((s) => s.title === "Brand new 3"));
  await picture("catalog");
  await commands.setUsdbEnabled(false);
  await until("local songs remain", () => rows().length === 41);
  await commands.setUsdbEnabled(true);
  await until("online songs return", () => rows().length === 28044);
}

export async function eveningSteps(report: Record<string, unknown>) {
  await until("songs are there", () => rows().length >= 41 && !scanning(), 90000);
  await until("the evening is known", () => party().revision >= 0 && !!usdb());
  setView("songs");
  await chooseLanguage("en");
  const left = await commands.editorSetting(LEFT);
  if (left) {
    await until("library after restart", () => rows().length === 28044 && !!usdb()?.connected, 30000);
    const wanted = JSON.parse(left) as string[];
    const restored = () => (party().stage.song ? [party().stage.song!.title, ...titles()] : titles());
    await until("saved queue", () => restored().length === wanted.length);
    expect("songs and order survived", JSON.stringify(restored()) === left);
    expect("light theme survived", settings().lightTheme);
    expect("pending request survived", !!party().requests[0]?.guest.fromBefore);
    await picture("restarted");
    const start = performance.now();
    for (const song of rows().slice(0, 181)) await commands.enqueue(song.id, null);
    report.longQueueMs = round(performance.now() - start);
    await until("200 entries rendered", () => entries().length >= 200);
    const moves = [];
    for (let i = 0; i < 10; i++) {
      const last = queue().at(-1)!;
      const start = performance.now();
      await commands.moveInQueue(last.id, 0);
      await until("last moved to first", () => queue()[0]?.id === last.id);
      moves.push(performance.now() - start);
    }
    report.moveMs = summary(moves);
    await commands.clearQueue();
    await until("queue cleared", () => !entries().length && !queue().length);
    await commands.disconnectUsdb();
    await until("credentials removed", () => !usdb()?.hasLogin && rows().length === 41);
    await commands.takeOverUltrastarDj();
    await commands.saveEditorSetting(LEFT, "");
    return;
  }
  report.queueMs = await addTwenty();
  await commands.moveInQueue(queue()[3]!.id, 1);
  await until("duet moved", () => titles()[1] === "Duet number 1");
  await picture("queue");
  const guest = rows().find((song) => song.title === "Party song 32")!;
  await commands.checkRequest(guest.id, "Guest");
  await until("request visible", () => party().requests.length === 1);
  await commands.acceptRequest(party().requests[0]!.id);
  await until("accepted", () => queue().at(-1)?.guest?.name === "Guest");
  await commands.checkRequest(rows().find((song) => song.title === "Party song 33")!.id, "Another guest");
  await library(report);
  await changeSettings({ lightTheme: true });
  await chooseLanguage("pl");
  await picture("light-pl");
  await commands.saveEditorSetting(LEFT, JSON.stringify(titles()));
}
