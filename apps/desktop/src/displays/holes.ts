/**
 * Where this window is open for a song's video: the core draws it below the page. The box of the Game Player card, the one
 * of the preview player, or the whole window while the game fills it.
 */
import { type Hole, type VideoOf, commands } from "../bindings";

/** undefined: the whole window. */
type Place = HTMLElement | undefined;

const boxes: Record<VideoOf, Place | null> = { Preview: null, Game: null };
/** The card's, while the game fills the window. */
let card: HTMLElement | null = null;
let layerIsOpen = false;
const told: Record<VideoOf, string> = { Preview: "null", Game: "null" };

/** For `GamePlayerWindow.videoBox` and `PreviewWindow.videoBox`. */
export const gameVideoBox = (box: HTMLElement | null) => {
  card = box;
  if (!layerIsOpen) open("Game", box);
};
export const previewVideoBox = (box: HTMLElement | null) => open("Preview", box);

/** The game fills the window, or no longer does. */
export function openWindowForGame(isOpen: boolean) {
  layerIsOpen = isOpen;
  open("Game", isOpen ? undefined : card);
}

function open(source: VideoOf, box: Place | null) {
  const before = boxes[source];
  if (before) resized.unobserve(before);
  boxes[source] = box;
  if (box) resized.observe(box);
  const isNeeded = Object.values(boxes).some((box) => box !== null);
  for (const event of MOVES) window[isNeeded ? "addEventListener" : "removeEventListener"](event, look, { capture: true });
  look();
}

/** What can move a box without changing its size: the DJ drags the card, scrolls, or opens something above it. */
const MOVES = ["resize", "scroll", "pointermove", "pointerup", "keyup"];
const resized = new ResizeObserver(look);
let waits = 0;

function look() {
  waits ||= requestAnimationFrame(() => {
    waits = 0;
    for (const source of ["Preview", "Game"] as const) {
      const box = boxes[source];
      const hole = box === null ? null : placeOf(box);
      const text = JSON.stringify(hole);
      if (told[source] === text) continue;
      told[source] = text;
      void commands.setVideoHole(source, hole).then((seesVideo) => {
        document.documentElement.toggleAttribute("data-sees-no-video", !seesVideo);
      });
    }
    cut(card && !layerIsOpen ? placeOf(card) : null);
  });
}

/** By its edges: rounding the width on its own would leave a line beside the picture. */
function placeOf(box: Place): Hole {
  const { left, top, right, bottom } = box?.getBoundingClientRect() ?? { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
  const [x, y] = [Math.round(left), Math.round(top)];
  return { x, y, width: Math.round(right) - x, height: Math.round(bottom) - y };
}

/** The card lies over the rest of the page, which has to be open below its box. */
function cut(hole: Hole | null) {
  const ground = document.querySelector<HTMLElement>(".ground");
  if (!ground) return;
  ground.style.clipPath = hole
    ? `path(evenodd, "M0 0H${innerWidth}V${innerHeight}H0Z M${hole.x} ${hole.y}h${hole.width}v${hole.height}h${-hole.width}Z")`
    : "";
}
