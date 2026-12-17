/**
 * `--check-part soak-<minutes>` (tools/soak-check.sh): an evening without a break. The songs of a small library one after
 * the other, sung by a generated voice, with what a DJ does between and during them. Every minute a report `minute-…`, and
 * one for every song in `check`. The tool measures the app from outside at the same time.
 */
import { listen } from "@tauri-apps/api/event";
import { type SongRow, commands, events } from "../bindings";
import { setPanel } from "../app-state";
import { expect, frame, problems, round, sleep, summary, until } from "../check-tools";
import { changeQuery, openDetails, rows, scanning } from "../library/state";
import { audio } from "../sound/audio";
import { card, heard, loadPreview } from "../sound/player";
import { askDisplays } from "./check";
import { DISPLAY_FRAMES } from "./game";
import { displays } from "./state";

const state = () => card()?.state;
const clockSec = () => card()?.position?.clockSec ?? 0;

/** What happens during a song; every song has another one in every round. */
const WAYS = ["whole", "pause", "skip", "stop early"] as const;

interface Sung {
  readonly minute: number;
  readonly song: string;
  readonly way: (typeof WAYS)[number];
  readonly where: "displays" | "single screen";
  readonly loadMs: number;
  /** What the song's clock gained on the core's, which never stops, over 15 s. */
  driftMs?: number;
  scores?: readonly string[] | undefined;
}

export async function soakSteps(report: Record<string, unknown>, minutes: number) {
  await until("the songs are there", () => rows().length > 0 && !scanning(), 30_000);
  await until("the sound is there", () => audio() !== undefined && card() !== undefined, 20_000);
  if (!audio()!.output.game.key.includes("uk_check")) throw new Error(`the game plays on ${audio()!.output.game.key}`);
  await commands.setMic(1, { deviceId: "uk_check_mic", side: "Mono" });
  // It hears the output: in the speakers it would hear itself
  await commands.setMixMuted(1, true);
  await commands.assignPlayer(1, "Beamer1");

  const start = performance.now();
  const minute = () => (performance.now() - start) / 60_000;
  const at = (what: string) => problems.push(`minute ${round(minute())}: ${what}`);
  await events.songFailed.listen(({ payload }) => void at(`${payload.title}: ${payload.reasons.join(" ")}`));
  const drawn: unknown[] = [];
  report.drawn = drawn;
  await listen(DISPLAY_FRAMES, ({ payload }) => void drawn.push(payload));
  await openBoth();

  const songs = [...rows()];
  const sung: Sung[] = [];
  report.sung = sung;
  const measuring = everyMinute(minute, minutes, () => sung.length);
  for (let number = 0; minute() < minutes; number++) {
    const known = problems.length;
    const song = songs[number % songs.length]!;
    await between(number, songs[(number + 1) % songs.length]!);
    sung.push(await sing(song, WAYS[(number + Math.floor(number / songs.length)) % WAYS.length]!, minute()));
    // Where in the evening it was
    if (problems.length > known) at(`after this: song ${number}, ${song.title}, ${sung.at(-1)!.way}`);
    if (problems.length > 40) break;
  }
  await measuring;
  report.minutes = round(minute());
  report.songs = sung.length;

  // As it was at the start: what is still there after this has been kept
  await commands.setSingleScreenMode("Off");
  for (const display of displays()!.displays) if (display.isOpen) await commands.closeDisplay(display.id);
  await until("the displays are closed", () => displays()!.displays.every(({ isOpen }) => !isOpen));
  await sleep(65_000);
  await commands.checkReport(`minute-${String(Math.ceil(minutes) + 2).padStart(4, "0")}`, JSON.stringify({ minute: round(minute()), state: "all closed" }));
}

async function openBoth() {
  await commands.openDisplay("Beamer1");
  await commands.openDisplay("Beamer2");
  await until("both displays are open", () => !!displays()?.displays.every((display) => display.isFullscreen));
}

/** Nothing plays. */
async function between(number: number, next: SongRow) {
  if (number % 2 === 0) {
    await loadPreview(next.id);
    await until("the preview plays", () => !!heard()?.isPlaying, 15_000);
    await sleep(4000);
    await commands.seekPreview((heard()?.lengthSec ?? 0) / 2);
    await sleep(3000);
    expect("the preview went on after the jump", !!heard()?.isPlaying);
    await commands.togglePreview();
    await until("the preview pauses", () => !heard()?.isPlaying);
    await commands.closePreview();
  }
  if (number % 3 === 1 && !displays()?.isSingleScreen) {
    await commands.closeDisplay("Beamer2");
    await until("a display is closed", () => displays()?.displays[1]?.isOpen === false);
    await sleep(1000);
    await commands.openDisplay("Beamer2");
    await until("and open again", () => displays()?.displays[1]?.isFullscreen === true);
  }
  // Two songs of six over the DJ's window
  if (number % 6 === 4) {
    await commands.setSingleScreenMode("On");
    await until("one screen for all", () => !!displays()?.isSingleScreen && displays()!.displays.every(({ isOpen }) => !isOpen));
  } else if (number % 6 === 0 && number > 0) {
    await commands.setSingleScreenMode("Off");
    await until("more screens again", () => displays()?.isSingleScreen === false);
    await openBoth();
  }
  setPanel(number % 2 ? "Settings" : "AudioOutput");
  await changeQuery({ search: "no" });
  await sleep(700);
  setPanel(undefined);
  openDetails(next.id);
  await sleep(700);
  openDetails(undefined);
  await changeQuery({ search: "" });
}

async function sing(song: SongRow, way: (typeof WAYS)[number], minute: number): Promise<Sung> {
  const asked = performance.now();
  await commands.loadSong({ Library: song.id }, true);
  const sung: Sung = {
    minute: round(minute), song: song.title, way, where: displays()?.isSingleScreen ? "single screen" : "displays",
    loadMs: round(performance.now() - asked),
  };
  await until(`${song.title} is loaded`, () => state() === "Loaded");
  if (state() !== "Loaded") return sung;
  if (sung.where === "displays") {
    await until("the stage sees a display", () => !!card()?.canGetReady);
    await commands.transport("GetReady");
    await until("get ready", () => state() === "Preview");
    await sleep(1500);
  }
  await commands.transport("Play");
  await until("it plays", () => state() === "Playing", 15_000);
  await sleep(2000);
  const before = (await commands.playerCard())?.position;
  await sleep(15_000);
  const after = (await commands.playerCard())?.position;
  if (before?.running && after?.running) {
    sung.driftMs = round((after.clockSec - before.clockSec - (after.atCoreSec - before.atCoreSec)) * 1000);
  }
  if (way === "pause") {
    await commands.transport("Pause");
    await until("it pauses", () => state() === "Paused");
    await sleep(4000);
    await commands.transport("Resume");
    await until("it goes on", () => state() === "Playing");
  } else if (way === "skip") {
    const was = clockSec();
    await commands.transport("SkipForward");
    await until("it skips", () => clockSec() > was || state() === "Score");
  } else if (way === "stop early") {
    await commands.transport("Stop");
  }
  const { startSec, endSec } = card()?.position?.timeline ?? { startSec: 0, endSec: 0 };
  await until("the scores", () => state() === "Score", (endSec - startSec + 20) * 1000);
  await sleep(5000);
  if (sung.where === "displays") sung.scores = (await askDisplays(1))[0]?.scores;
  await commands.transport("Home");
  await until("nothing is on stage", () => state() !== "Score");
  return sung;
}

/** Until the end, whatever happens meanwhile. */
async function everyMinute(minute: () => number, minutes: number, songs: () => number) {
  let was = await commands.videoStats();
  for (let number = 1; number <= minutes; number++) {
    while (minute() < number) await sleep(200);
    const frames: number[] = [];
    let last = await frame();
    for (const end = last + 5000; last < end;) {
      const now = await frame();
      frames.push(now - last);
      last = now;
    }
    const drift = await commands.songDrift();
    const now = await commands.videoStats();
    const video = now.map(({ window, source, received, shown, discarded }) => {
      const old = was.find((it) => it.window === window && it.source === source);
      // A window that was opened again counts from 0
      const since = old && old.received <= received ? old : { received: 0, shown: 0, discarded: 0 };
      return { window, source, received: received - since.received, shown: shown - since.shown, discarded: discarded - since.discarded };
    });
    was = now;
    await commands.checkReport(`minute-${String(number).padStart(4, "0")}`, JSON.stringify({
      minute: round(minute()), songs: songs(), state: state(), drift, singleScreen: displays()?.isSingleScreen,
      djWindow: { fps: round((frames.length * 1000) / frames.reduce((a, b) => a + b, 0)), frameMs: summary(frames) },
      displays: await askDisplays(5), video, pageElements: document.querySelectorAll("*").length, problems: problems.length,
    }));
  }
}
