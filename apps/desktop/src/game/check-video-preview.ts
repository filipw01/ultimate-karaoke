/**
 * `--check-part video-preview` (CHECK_PART of tools/song-check.sh, with tools/youtube-stand-in.py and the fake engine): a song is
 * opened in the editor and a YouTube video is played in its window with the song's files.
 */
import { chooseLanguage, setView } from "../app-state";
import { commands } from "../bindings";
import { all, click, expect, one, round, sleep, until } from "../check-tools";
import { edit } from "../creator/state";
import { rows, scanning } from "../library/state";
import { audio } from "../sound/audio";
import { heard } from "../sound/player";

const named = (name: string) => all<HTMLButtonElement>(".uke-previewer button, .uke-dialog button").find((it) => it.ariaLabel?.startsWith(name));
const shownSec = () => {
  const [minutes, seconds] = (one(".uke-previewer .uke-time")?.textContent ?? "0:0").split(":");
  return Number(minutes) * 60 + Number(seconds);
};
const isOpen = () => !!one(".uke-video.open");
const ground = () => one(".ground")!.style.clipPath;

async function shot(name: string) {
  await commands.checkReport(`step-${name}`, "{}");
  await sleep(900);
}

/** From the address of a video to its picture. */
async function play(address: string, seconds = 60) {
  const field = one<HTMLInputElement>('.uke-dialog input[type="text"]')!;
  field.value = address;
  field.dispatchEvent(new InputEvent("input", { bubbles: true }));
  await sleep(100);
  const start = performance.now();
  click(named("Preview"), "the video's preview");
  await until("it loads", () => !!one(".uke-previewer"), 2000);
  expect("the page is closed while it loads", ground() === "");
  await until("the video plays", isOpen, seconds * 1000);
  return round(performance.now() - start);
}

/**
 * Only YouTube's stand-in on this computer (tools/youtube-stand-in.py, which says so in its version) may be asked: the real
 * YouTube is asked only with the owner's word (overseer, 2026-12-19, after a check asked it for an invented video).
 */
const STAND_IN = /\+stand-in$/;

async function onlyTheStandIn() {
  let version: string | null | undefined;
  for (let tries = 0; !version && tries < 100; tries++) {
    version = (await commands.ytDlp()).version;
    if (!version) await sleep(200);
  }
  if (!version || !STAND_IN.test(version)) {
    throw new Error(`refused: yt-dlp ${version ?? "is missing"} is not the stand-in of tools/youtube-stand-in.py, and the real YouTube is asked only with the owner's word`);
  }
}

export async function videoPreviewSteps(report: Record<string, unknown>, address: string) {
  await onlyTheStandIn();
  await until("a song is there", () => rows().length > 0 && !scanning(), 30_000);
  await until("the sound is there", () => audio() !== undefined, 20_000);
  if (!audio()!.output.preview.key.includes("uk_check")) throw new Error(`the preview plays on ${audio()!.output.preview.key}`);
  await commands.loadPreview(rows()[0]!.id);
  await chooseLanguage("en");
  setView("workshop");
  await sleep(300);
  await edit(rows()[0]);
  await until("the editor is open", () => !!one(".uk-editor canvas"), 60_000);
  click(all(".uke-tool").find((it) => it.ariaLabel === "Song files"), "Song files");
  await until("its window is open", () => !!one(".uke-dialog"));
  await until("with the video's address", () => !!one(".uke-dialog .toggle"));
  if (one(".uke-dialog .toggle")!.ariaChecked !== "true") click(".uke-dialog .toggle");

  report.firstMs = await play(address);
  expect("the DJ's preview gave the player to the video", heard()?.song?.id.startsWith("youtube::") === true);
  await until("the page is open below it", () => ground().includes("evenodd"), 1000);
  const [before] = (await commands.videoStats()).filter(({ source }) => source === "Preview");
  await sleep(3000);
  const [after] = (await commands.videoStats()).filter(({ source }) => source === "Preview");
  report.pictures = `${(after?.shown ?? 0) - (before?.shown ?? 0)} shown of ${(after?.received ?? 0) - (before?.received ?? 0)} in 3 s`;
  expect("its pictures are shown", (after?.shown ?? 0) > (before?.shown ?? 0) + 30);
  expect("its time goes on", shownSec() >= 2);
  await shot("1-preview");

  click(named("Pause"), "pause");
  await until("it pauses", () => !!named("Play") && !heard()?.isPlaying);
  expect("its picture stays", isOpen());
  const time = one<HTMLInputElement>('.uke-previewer input[type="range"]')!;
  const jump = (sec: number) => {
    time.value = String(sec);
    time.dispatchEvent(new InputEvent("input", { bubbles: true }));
    time.dispatchEvent(new Event("change", { bubbles: true }));
  };
  report.lengthSec = Number(time.max);
  jump(20);
  await until("it jumps", () => Math.abs(shownSec() - 20) <= 1);
  click(named("Play"), "play");
  await until("it goes on", () => shownSec() > 21);
  jump(Number(time.max) - 3);
  await until("it ends", () => !!named("Play") && !isOpen(), 15_000);
  click(named("Play"), "play again");
  await until("it plays from the start", () => isOpen() && shownSec() < 5, 15_000);

  // At once from one to the same again: nothing of the first may stop the second
  click(named("Close the preview"), "close");
  await until("the preview is gone", () => !one(".uke-previewer"));
  report.againMs = await play(address);
  await sleep(1500);
  expect("it still plays", isOpen() && heard()?.isPlaying === true);
  await shot("2-again");
  // Stopped while it loads
  click(named("Close the preview"), "close");
  await sleep(50);
  click(named("Preview"), "the video's preview");
  click(named("Close the preview"), "close");
  await sleep(2500);
  expect("nothing plays after that", !heard()?.song && ground() === "");

  await play(address);
  click(".uke-dialog .head button");
  await until("closing the window ends it", () => !one(".uke-dialog") && !heard()?.song && ground() === "");
  await sleep(500);
  await shot("3-closed");
}
