/** Native video appears under the TV or inside the editor's Song files dialog. */
import { type Hole, type VideoOf, commands } from "../bindings";

/** undefined: the whole window. */
type Place = HTMLElement | undefined;

const boxes: Record<VideoOf, Place | null> = { Preview: null, Game: null };
const told: Record<VideoOf, string> = { Preview: "null", Game: "null" };

export function editorVideoBox(box: HTMLElement | null) {
  open("Preview", box);
}

export function openWindowForGame(isOpen: boolean) {
  open("Game", isOpen ? undefined : null);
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

/** What can move a box without changing its size: scrolling or moving the dialog. */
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
    cut(boxes.Preview ? [placeOf(boxes.Preview)] : []);
  });
}

/** By its edges: rounding the width on its own would leave a line beside the picture. */
function placeOf(box: Place): Hole {
  const { left, top, right, bottom } = box?.getBoundingClientRect() ?? {
    left: 0,
    top: 0,
    right: innerWidth,
    bottom: innerHeight,
  };
  const [x, y] = [Math.round(left), Math.round(top)];
  return { x, y, width: Math.round(right) - x, height: Math.round(bottom) - y };
}

/** Leave the native video visible beneath the editor's dialog. */
function cut(holes: Hole[]) {
  const shell = document.querySelector<HTMLElement>(".shell");
  if (!shell) return;
  const each = holes.map(({ x, y, width, height }) => `M${x} ${y}h${width}v${height}h${-width}Z`);
  shell.style.clipPath = holes.length ? `path(evenodd, "M0 0H${innerWidth}V${innerHeight}H0Z ${each.join(" ")}")` : "";
}
