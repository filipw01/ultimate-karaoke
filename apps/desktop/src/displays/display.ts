/** The page of a singers' display. */
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type DisplayId, type DisplaysView, type Texts, commands, events } from "../bindings";
import { actionOf } from "../shortcuts";
import { showGame } from "./game";

const POINTER_STAYS_MS = 2000;
const DOUBLE_CLICK_MS = 600;

const id: DisplayId = getCurrentWindow().label === "display-2" ? "Beamer2" : "Beamer1";
let texts: Texts | undefined;
let isFullscreen = false;
let hasCode = false;

const canvas = document.createElement("canvas");
document.body.append(canvas);

async function readTexts() {
  texts = await commands.appTexts(navigator.language);
  document.documentElement.lang = texts.language;
}

const showCode = (on: boolean) => void commands.showSongbookCode(on);
const setFullscreen = (on: boolean) => void commands.setDisplayFullscreen(id, on);

/** The DJ may have clicked the display last: the keys that a song needs work here too. */
function commandKey(event: KeyboardEvent): boolean {
  const action = actionOf(event, "page")?.do;
  if (action === "play") void commands.playerCard().then((card) => card?.canPlay && commands.transport(card.playButton));
  else if (action === "stop") void commands.transport("Stop");
  else if (action === "skipForward") void commands.transport("SkipForward");
  else if (action === "skipToLyrics") void commands.transport("SkipToLyrics");
  else return false;
  return true;
}

// The pointer is in the way of the lyrics
let pointerTimer = 0;
function showPointerForAWhile() {
  document.documentElement.classList.remove("hides-pointer");
  clearTimeout(pointerTimer);
  if (isFullscreen) pointerTimer = setTimeout(() => document.documentElement.classList.add("hides-pointer"), POINTER_STAYS_MS);
}

function look({ displays, isCodeFullScreen }: DisplaysView) {
  hasCode = isCodeFullScreen;
  const now = displays.find((display) => display.id === id)?.isFullscreen ?? false;
  if (now === isFullscreen) return;
  isFullscreen = now;
  showPointerForAWhile();
}

async function main() {
  await readTexts();
  const game = showGame(canvas, (key) => texts?.texts[key] ?? `⟦${key}⟧`, id === "Beamer2" ? 2 : 1);

  const tellHole = () =>
    commands.setVideoHole("Game", { x: 0, y: 0, width: innerWidth, height: innerHeight })
      .then((seesVideo) => document.documentElement.classList.toggle("sees-video", seesVideo));
  addEventListener("resize", tellHole);
  void tellHole();

  addEventListener("pointermove", showPointerForAWhile);
  addEventListener("contextmenu", (event) => event.preventDefault());
  // Two quick clicks on the code open and close it: that is no wish for fullscreen
  let clickedCodeAt = -Infinity;
  addEventListener("click", (event) => {
    const does = game.clickAt(event.clientX, event.clientY);
    if (!does) return;
    clickedCodeAt = event.timeStamp;
    showCode(does === "open");
  });
  addEventListener("dblclick", (event) => {
    if (event.timeStamp - clickedCodeAt > DOUBLE_CLICK_MS) setFullscreen(!isFullscreen);
  });
  addEventListener("keydown", (event) => {
    if (hasCode) {
      event.preventDefault();
      return showCode(false);
    }
    const command = event.ctrlKey || event.metaKey;
    if (command && !event.altKey && !event.repeat && commandKey(event)) return event.preventDefault();
    if (command || event.altKey) return;
    if (event.key === "f" || event.key === "F") setFullscreen(!isFullscreen);
    // Escape never closes the window
    else if (event.key === "Escape" && isFullscreen) setFullscreen(false);
    else return;
    event.preventDefault();
  });

  await listen("language-changed", () => void readTexts().then(game.changed));
  await events.displaysChanged.listen(({ payload }) => look(payload));
  look(await commands.displays());
  if ((await commands.appInfo()).check) (await import("./check")).answerChecks(getCurrentWindow().label, game);
}

void main();
