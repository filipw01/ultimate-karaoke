/** The page of a singers' display. */
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type DisplayId, type DisplaysView, type Texts, commands, events } from "../bindings";
import { showGame } from "./game";

const POINTER_STAYS_MS = 2000;

const id: DisplayId = getCurrentWindow().label === "display-2" ? "Beamer2" : "Beamer1";
let texts: Texts | undefined;
let isFullscreen = false;

const canvas = document.createElement("canvas");
document.body.append(canvas);

async function readTexts() {
  texts = await commands.appTexts(navigator.language);
  document.documentElement.lang = texts.language;
}

const setFullscreen = (on: boolean) => void commands.setDisplayFullscreen(id, on);

// The pointer is in the way of the lyrics
let pointerTimer = 0;
function showPointerForAWhile() {
  document.documentElement.classList.remove("hides-pointer");
  clearTimeout(pointerTimer);
  if (isFullscreen) pointerTimer = setTimeout(() => document.documentElement.classList.add("hides-pointer"), POINTER_STAYS_MS);
}

function look({ displays }: DisplaysView) {
  const now = displays.find((display) => display.id === id)?.isFullscreen ?? false;
  if (now === isFullscreen) return;
  isFullscreen = now;
  showPointerForAWhile();
}

async function main() {
  await readTexts();
  const game = showGame(canvas, (key) => texts?.texts[key] ?? `⟦${key}⟧`);

  const tellHole = () =>
    commands.setVideoHole("Game", { x: 0, y: 0, width: innerWidth, height: innerHeight })
      .then((seesVideo) => document.documentElement.classList.toggle("sees-video", seesVideo));
  addEventListener("resize", tellHole);
  void tellHole();

  addEventListener("pointermove", showPointerForAWhile);
  addEventListener("contextmenu", (event) => event.preventDefault());
  addEventListener("dblclick", (event) => {
    if (!game.clickAt(event.clientX, event.clientY)) setFullscreen(!isFullscreen);
  });
  addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key === "f" || event.key === "F") setFullscreen(!isFullscreen);
    // Escape never closes the window
    else if (event.key === "Escape" && isFullscreen) setFullscreen(false);
    else return;
    event.preventDefault();
  });

  await events.displaysChanged.listen(({ payload }) => look(payload));
  look(await commands.displays());
}

void main();
