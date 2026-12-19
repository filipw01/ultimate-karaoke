/**
 * `--check-part song` (tools/song-check.sh): one song from Load to the scores, with the sound, its video and a voice in the
 * microphone, and once more with the keys of the game. The tool has made the silent output and the microphone that hears it.
 */
import { setMode, setView, view } from "../app-state";
import { commands } from "../bindings";
import { expect, frame, overTheSong, press, round, sleep, summary, until } from "../check-tools";
import { rows, scanning } from "../library/state";
import { audio } from "../sound/audio";
import { card, loadPreview } from "../sound/player";
import { isCodeFullScreen, songbook } from "../sound/songbook";
import { gameReport, scores } from "./check-game";

/** The tool takes a picture of the screen. */
async function shot(name: string) {
  await commands.checkReport(`step-${name}`, "{}");
  await sleep(900);
}

async function measured(seconds: number) {
  const before = await commands.videoStats();
  const gaps: number[] = [];
  const start = await frame();
  let last = start;
  while (last - start < seconds * 1000) {
    const now = await frame();
    gaps.push(now - last);
    last = now;
  }
  const after = await commands.videoStats();
  return {
    window: { fps: round((gaps.length * 1000) / (last - start)), frameMs: summary(gaps) },
    game: gameReport(seconds),
    video: after.map(({ source, received, shown, discarded }) => {
      const was = before.find((it) => it.source === source);
      return `${source}: ${shown - (was?.shown ?? 0)} of ${received - (was?.received ?? 0)} pictures shown, ${discarded - (was?.discarded ?? 0)} discarded`;
    }),
  };
}

/** In circles over the library, as a hand would: the video has to stay in its place in the card. */
function dragCard() {
  const head = document.querySelector<HTMLElement>(".ukd-player-head")!;
  // No real pointer is down
  head.setPointerCapture = () => {};
  const box = head.getBoundingClientRect();
  const [x, y] = [box.left + 40, box.top + 10];
  const tell = (type: string, clientX: number, clientY: number) =>
    head.dispatchEvent(new PointerEvent(type, { clientX, clientY, bubbles: true, button: type === "pointerdown" ? 0 : -1 }));
  tell("pointerdown", x, y);
  let next = requestAnimationFrame(function move(now) {
    tell("pointermove", x - 200 + 200 * Math.cos(now / 500), y + 120 + 120 * Math.sin(now / 500));
    next = requestAnimationFrame(move);
  });
  return () => {
    cancelAnimationFrame(next);
    tell("pointermove", x, y);
    tell("lostpointercapture", x, y);
  };
}

const state = () => card()?.state;
const isGameUp = () => !!document.querySelector(".game-layer canvas");

export async function songSteps(report: Record<string, unknown>) {
  await until("a song is there", () => rows().length > 0 && !scanning(), 30_000);
  await until("the sound is there", () => audio() !== undefined && card() !== undefined, 20_000);
  const song = rows()[0]!;
  const output = audio()!.output.game.key;
  // Anything else could be heard
  if (!output.includes("uk_check")) throw new Error(`the game plays on ${output}`);
  // The panel's list has only real microphones; the tool gives the audio layer this one under its own name
  await commands.setMic(1, { deviceId: "uk_check_mic", side: "Mono" });
  // It hears the output: in the speakers it would hear itself
  await commands.setMixMuted(1, true);
  await until("player 1 has the microphone", () => !!audio()!.input.players[0]!.mic?.deviceId.includes("uk_check_mic"));
  // The preview and the card are on the Songs page
  setMode("dj");

  // --- The preview ---
  await loadPreview(song.id);
  await until("the preview shows its video", () => !!document.querySelector(".right-panel .ukd-video"), 15_000);
  await sleep(500);
  report.preview = await measured(3);
  await shot("1-preview");
  await commands.closePreview();

  // --- On stage, with the DJ's page ---
  const start = performance.now();
  report.load = await commands.loadSong({ Library: song.id }, true);
  report.loadMs = round(performance.now() - start);
  await until("it can be played", () => state() === "Loaded" && !!card()?.canPlay);
  await sleep(500);
  await shot("2-loaded");

  // --- Between songs: the loaded song's picture runs behind the TV ---
  setView("sing");
  const between = () => document.querySelector<HTMLElement>(".tv-between")?.dataset.picture;
  await until("the TV between songs has the song's picture", () => between() === "Shown", 10_000);
  report.betweenPicture = between();
  // The ground fades in half a second
  await sleep(800);
  await shot("2-between");
  setMode("dj");

  await commands.startSyncTest();
  await until("the sync test brings the game view", () => isGameUp() && !!document.querySelector(".game-bar"));
  await sleep(1500);
  await shot("3-sync-test");
  press("ArrowRight");
  expect("its fader takes the keys", !!document.activeElement?.closest(".game-bar"));
  press("Escape");
  await until("Esc ends it", () => !audio()!.output.syncTestRuns && !isGameUp());

  await commands.switchSongbook("Running", true);
  await until("the songbook runs", () => !!songbook()?.url);
  report.songbook = songbook()?.status;
  await sleep(300);
  await commands.showSongbookCode(true);
  await until("the code fills the window", () => isCodeFullScreen() && !!document.querySelector(".ukd-full-code"));
  await shot("3-songbook-code");
  await sleep(1500);
  // Only if the tool has something to click with
  report.codeClosedByClick = !isCodeFullScreen();
  await commands.showSongbookCode(true);
  await until("the code is there again", isCodeFullScreen);

  // --- The game ---
  await commands.transport("GetReady");
  await until("get ready fills the window", () => state() === "Preview" && isGameUp());
  await commands.showSongbookCode(false);
  await sleep(700);
  await shot("4-get-ready");
  await commands.showSongbookCode(true);
  await until("the code is over it", isCodeFullScreen);
  await commands.transport("Play");
  await until("the countdown", () => state() === "Countdown");
  await until("the code made room for the song", () => !isCodeFullScreen(), 1000);
  await commands.switchSongbook("Running", false);
  await shot("4-countdown");
  await until("it plays", () => state() === "Playing");
  await sleep(2500);
  const behind = [...document.querySelectorAll(".ground *, .ukd-player, .ukd-player *")];
  expect("nothing of the DJ's page is seen behind the game", behind.length > 0 && behind.every((it) => getComputedStyle(it).visibility === "hidden"));
  await shot("5-playing");
  report.playing = await measured(5);
  await commands.transport("Pause");
  await until("it pauses", () => state() === "Paused");
  await shot("5-paused");
  await commands.transport("Resume");
  await until("it goes on", () => state() === "Playing");
  const { timeline } = card()!.position!;
  // One from YouTube: minutes, and nobody sings
  const isLong = timeline.endSec - timeline.startSec > 60;
  if (isLong && song.title.endsWith("to its end")) {
    const left = timeline.endSec - card()!.position!.clockSec;
    report.wholeSong = { seconds: round(timeline.endSec - timeline.startSec), ...(await measured(left - 5)) };
    expect("it still plays shortly before its end", state() === "Playing");
  } else if (isLong) {
    await sleep(3000);
    await commands.transport("Stop");
  }
  await until("the scores", () => state() === "Score", 30_000);
  const sinceScores = performance.now();
  await sleep(4500);
  await shot("6-scores");
  report.scores = scores();
  report.hearing = await commands.songHearing();
  if (!isLong) expect("somebody sang", scores().length === 1 && !scores()[0]!.includes(": 0 of"));
  await until("the TV comes back by itself", () => !isGameUp() && view() === "sing", 12_000);
  report.scoresStayedSec = round((performance.now() - sinceScores) / 1000);
  setMode("dj");
  await until("the card shows the last picture", () => !!document.querySelector(".ukd-player .ukd-video"));
  await sleep(500);
  await shot("6-card");
  const stopDragging = dragCard();
  report.dragging = await measured(3);
  await shot("6-dragged");
  stopDragging();

  // --- Once more, with the game's own keys ---
  await commands.transport("Play");
  await until("the game fills the window again", isGameUp);
  await until("it plays again", () => state() === "Playing", 15_000);
  await sleep(1000);
  document.querySelector(".game-layer")!.dispatchEvent(new PointerEvent("pointermove", { clientX: 400, clientY: 300, bubbles: true }));
  await sleep(500);
  report.overTheSong = overTheSong();
  expect("the pointer brings nothing over the song", (report.overTheSong as string[]).length === 0);
  await shot("7-nothing-over-it");
  press(" ");
  await until("Space pauses, with the pause screen", () => state() === "Paused" && !!document.querySelector(".tv-pause"));
  await shot("7-paused");
  press(" ");
  await until("Space goes on", () => state() === "Playing");
  const gain = audio()!.output.game.gain;
  press("ArrowDown");
  await until("↓ turns it down", () => audio()!.output.game.gain < gain);
  const at = card()!.position!.clockSec;
  press("ArrowRight");
  await until("→ skips", () => (card()!.position?.clockSec ?? 0) > at + 5 || state() === "Score");
  if (state() === "Playing") press("e", "", true);
  await until("Ctrl+E shows the scores", () => state() === "Score");
  await sleep(4500);
  await shot("8-scores");
  press("Escape");
  await until("Esc goes back to the TV", () => !isGameUp() && !!document.querySelector(".tv"));
  await sleep(300);
  await shot("9-back-on-the-tv");
}
