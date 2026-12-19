/**
 * `--check-part soak-<minutes>` (tools/soak-check.sh): an evening without a break. The songs of a small library one after
 * the other, sung by a generated voice, with what a DJ does between and during them. Every minute a report `minute-…`, and
 * one for every song in `check`. The tool measures the app from outside at the same time.
 */
import { listen } from "@tauri-apps/api/event";
import { type SongHearing, type SongRow, commands, events } from "../bindings";
import { setView, setPanel } from "../app-state";
import { expect, frame, problems, round, sleep, summary, until } from "../check-tools";
import { changeQuery, openDetails, rows, scanning } from "../library/state";
import { audio } from "../sound/audio";
import { card, heard, loadPreview } from "../sound/player";
import { gameReport, scores } from "./check-game";
import { GAME_FRAMES } from "./game";

const state = () => card()?.state;
const clockSec = () => card()?.position?.clockSec ?? 0;

/** What happens during a song; every song has another one in every round. */
const WAYS = ["whole", "pause", "skip", "stop early"] as const;

interface Sung {
  readonly minute: number;
  readonly song: string;
  readonly way: (typeof WAYS)[number];
  readonly loadMs: number;
  /** What the song's clock gained on the core's, which never stops, over 15 s. */
  driftMs?: number;
  scores?: readonly string[];
  /** How late its tones came to the scorer, and what the microphone's stream lost. */
  hearing?: SongHearing | null;
}

export async function soakSteps(report: Record<string, unknown>, minutes: number) {
  await until("the songs are there", () => rows().length > 0 && !scanning(), 30_000);
  await until("the sound is there", () => audio() !== undefined && card() !== undefined, 20_000);
  if (!audio()!.output.game.key.includes("uk_check")) throw new Error(`the game plays on ${audio()!.output.game.key}`);
  await commands.setMic(1, { deviceId: "uk_check_mic", side: "Mono" });
  // It hears the output: in the speakers it would hear itself
  await commands.setMixMuted(1, true);
  // The preview's picture is on the Songs page; the TV comes by itself with each song
  setView("songs");

  const start = performance.now();
  const minute = () => (performance.now() - start) / 60_000;
  const at = (what: string) => problems.push(`minute ${round(minute())}: ${what}`);
  await events.songFailed.listen(({ payload }) => void at(`${payload.title}: ${payload.reasons.join(" ")}`));
  const drawn: unknown[] = [];
  report.drawn = drawn;
  await listen(GAME_FRAMES, ({ payload }) => void drawn.push(payload));

  const songs = [...rows()];
  const sung: Sung[] = [];
  report.sung = sung;
  const measuring = everyMinute(minute, minutes, () => sung.length);
  for (let number = 0; minute() < minutes; number++) {
    const known = problems.length;
    const song = songs[number % songs.length]!;
    await between(number, songs[(number + 1) % songs.length]!);
    sung.push(await sing(number, song, WAYS[(number + Math.floor(number / songs.length)) % WAYS.length]!, minute()));
    // Where in the evening it was
    if (problems.length > known) at(`after this: song ${number}, ${song.title}, ${sung.at(-1)!.way}`);
    if (problems.length > 40) break;
  }
  await measuring;
  report.minutes = round(minute());
  report.songs = sung.length;

  // As it was at the start: what is still there after this has been kept
  expect("the game is gone from the window", gameReport(1) === null);
  await sleep(65_000);
  await commands.checkReport(`minute-${String(Math.ceil(minutes) + 2).padStart(4, "0")}`, JSON.stringify({ minute: round(minute()), state: "nothing plays" }));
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
  setPanel(number % 2 ? "Settings" : "AudioOutput");
  await changeQuery({ search: "no" });
  await sleep(700);
  setPanel(undefined);
  openDetails(next.id);
  await sleep(700);
  openDetails(undefined);
  await changeQuery({ search: "" });
}

async function sing(number: number, song: SongRow, way: (typeof WAYS)[number], minute: number): Promise<Sung> {
  const asked = performance.now();
  await commands.loadSong({ Library: song.id }, true);
  const sung: Sung = {
    minute: round(minute), song: song.title, way, loadMs: round(performance.now() - asked),
  };
  await until(`${song.title} is loaded`, () => state() === "Loaded");
  if (state() !== "Loaded") return sung;
  if (number % 2) {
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
  sung.scores = scores();
  sung.hearing = await commands.songHearing();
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
    const video = now.map(({ source, received, shown, discarded }) => {
      const old = was.find((it) => it.source === source);
      const since = old ?? { received: 0, shown: 0, discarded: 0 };
      return { source, received: received - since.received, shown: shown - since.shown, discarded: discarded - since.discarded };
    });
    was = now;
    await commands.checkReport(`minute-${String(number).padStart(4, "0")}`, JSON.stringify({
      minute: round(minute()), songs: songs(), state: state(), drift,
      window: { fps: round((frames.length * 1000) / frames.reduce((a, b) => a + b, 0)), frameMs: summary(frames) },
      game: gameReport(5), video, pageElements: document.querySelectorAll("*").length, problems: problems.length,
    }));
  }
}
