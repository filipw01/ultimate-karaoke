/**
 * `--check-part song` (tools/song-check.sh): one song from Load to the scores, with the sound, its video and a voice in the
 * microphone: first on the displays, then over this window in single-screen mode. The tool has made the silent output and the
 * microphone that hears it.
 */
import { commands } from "../bindings";
import { expect, frame, press, round, sleep, summary, until } from "../check-tools";
import { rows, scanning } from "../library/state";
import { audio } from "../sound/audio";
import { card, loadPreview } from "../sound/player";
import { songbook } from "../sound/songbook";
import { askDisplays } from "./check";
import { displays } from "./state";

/** The tool takes a picture of all screens. */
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
    djWindow: { fps: round((gaps.length * 1000) / (last - start)), frameMs: summary(gaps) },
    displays: await askDisplays(seconds),
    video: after.map(({ window, source, received, shown, discarded }) => {
      const was = before.find((it) => it.window === window && it.source === source);
      return `${window} ${source}: ${shown - (was?.shown ?? 0)} of ${received - (was?.received ?? 0)} pictures shown, ${discarded - (was?.discarded ?? 0)} discarded`;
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

  // --- The preview, in this window ---
  await loadPreview(song.id);
  await until("the preview shows its video", () => !!document.querySelector(".right-panel .ukd-video"), 15_000);
  await sleep(500);
  report.preview = await measured(3);
  await shot("1-preview");
  await commands.closePreview();

  // --- On the displays ---
  await commands.openDisplay("Beamer1");
  await commands.openDisplay("Beamer2");
  await until("both displays are fullscreen", () => !!displays()?.displays.every((display) => display.isFullscreen));
  await commands.assignPlayer(1, "Beamer1");
  const start = performance.now();
  report.load = await commands.loadSong({ Library: song.id }, true);
  report.loadMs = round(performance.now() - start);
  await until("it is loaded", () => state() === "Loaded");
  // A display counts when its page is there, a moment after its window
  await until("the stage sees a display", () => !!card()?.canGetReady);

  await commands.startSyncTest();
  await sleep(1500);
  await shot("2-sync-test");
  await commands.stopSyncTest();

  // Never with its public link: the tool has switched that off
  if (songbook()?.status.isPublic) throw new Error("the songbook would be on the internet");
  await commands.switchSongbook("Running", true);
  await until("the songbook runs", () => !!songbook()?.url);
  report.songbook = songbook()?.status;
  await sleep(300);
  await commands.showSongbookCode(true);
  await until("the code fills the displays", () => !!displays()?.isCodeFullScreen);
  await shot("2-songbook-code");
  await sleep(1500);
  // Only if the tool has something to click with
  report.codeClosedByClick = !displays()?.isCodeFullScreen;
  await commands.showSongbookCode(true);
  await until("the code is there again", () => !!displays()?.isCodeFullScreen);

  await commands.transport("GetReady");
  await until("get ready", () => state() === "Preview");
  await sleep(700);
  await shot("2-get-ready");
  await commands.transport("Play");
  await until("the countdown", () => state() === "Countdown");
  await until("the code made room for the song", () => !displays()?.isCodeFullScreen, 1000);
  await commands.switchSongbook("Running", false);
  await shot("3-countdown");
  await until("it plays", () => state() === "Playing");
  await until("the card shows the video", () => !!document.querySelector(".ukd-player .ukd-video"), 5000);
  await sleep(2500);
  await shot("4-playing");
  report.playing = await measured(5);
  const stopDragging = dragCard();
  report.dragging = await measured(3);
  await shot("4-dragged");
  stopDragging();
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
  await sleep(4500);
  await shot("6-scores");
  report.scores = await askDisplays(1);
  if (!isLong) expect("somebody sang", report.scores instanceof Array && !JSON.stringify(report.scores).includes(": 0 of"));

  // --- Over this window ---
  await commands.setSingleScreenMode("On");
  await until("one screen for all", () => !!displays()?.isSingleScreen && displays()!.displays.every((display) => !display.isOpen));
  await commands.transport("Play");
  await until("the game fills this window", () => !!document.querySelector(".game-layer canvas"));
  await until("it plays again", () => state() === "Playing", 15_000);
  await sleep(2500);
  const behind = [...document.querySelectorAll(".ground *, .ukd-player, .ukd-player *")];
  expect("nothing of the DJ's page is seen behind the game", behind.length > 0 && behind.every((it) => getComputedStyle(it).visibility === "hidden"));
  await shot("7-single-screen");
  report.singleScreen = await measured(4);
  document.querySelector(".game-layer")!.dispatchEvent(new PointerEvent("pointermove", { clientX: 400, clientY: 300, bubbles: true }));
  await until("the bar comes with the pointer", () => !!document.querySelector(".game-bar"), 1000);
  await shot("7-single-screen-bar");
  await until("and goes without it", () => !document.querySelector(".game-bar"), 5000);
  press(" ");
  await until("Space pauses", () => state() === "Paused");
  press(" ");
  await until("Space goes on", () => state() === "Playing");
  const gain = audio()!.output.game.gain;
  press("ArrowDown");
  await until("↓ turns it down", () => audio()!.output.game.gain < gain);
  const at = card()!.position!.clockSec;
  press("ArrowRight");
  await until("→ skips", () => (card()!.position?.clockSec ?? 0) > at + 5 || state() === "Score");
  if (state() === "Playing") press("Escape");
  await until("Esc shows the scores", () => state() === "Score");
  await sleep(4500);
  await shot("8-single-screen-scores");
  press("Escape");
  await until("Esc goes back to the DJ", () => !document.querySelector(".game-layer"));
  await sleep(300);
  await shot("9-back");
  expect("the video is gone from the window", (await commands.videoStats()).every(({ window }) => window === "main"));
}
