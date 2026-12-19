/** The game on a canvas, as the core tells it. */
import { Channel } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import {
  type FrameCounts,
  type GameMessage,
  type Picture,
  type Surroundings,
  FrameMonitor,
  blurPicture,
  createPainter,
  createScreen,
  drawScreen,
  isCodeAt,
  isMoving,
  receive,
  warmUp,
} from "@uk/game-view";
import { commands } from "../bindings";
import { pictureOf } from "../library/picture";
import { compareClocks, coreNowSec } from "../sound/clock";

/** With `@uk/game-view`'s messages come the pictures of the song: what there is, and where. */
interface PicturesMessage {
  readonly type: "pictures";
  readonly songId: string | null;
  readonly hasBackground: boolean;
}

export interface Game {
  /** The songbook's code is there: a click opens it. */
  isCodeAt(x: number, y: number): boolean;
  /** Draws again: the texts are others. */
  changed(): void;
  stop(): void;
  /** For a check, as what follows. */
  readonly frames: { at: number; cost: number }[];
  readonly screen: ReturnType<typeof createScreen>;
}

const NONE: Surroundings["pictures"] = { logo: null, cover: null, blurred: null, background: null };
/** After each song: how evenly it was drawn (`FrameCounts`). */
export const GAME_FRAMES = "game-frames";
/** Of the frames drawn last. */
const REMEMBERED = 1200;

/** For a check: the one on the window now. */
export let shownGame: Game | undefined;

export function showGame(canvas: HTMLCanvasElement, t: Surroundings["t"]): Game {
  const painter = createPainter(canvas.getContext("2d")!);
  const screen = createScreen();
  const frames: Game["frames"] = [];
  const monitor = new FrameMonitor((counts: FrameCounts) => void emit(GAME_FRAMES, counts));
  let pictures = NONE;
  let newest: PicturesMessage | undefined;
  let waits = 0;
  let isStopped = false;

  const around = (): Surroundings => ({
    width: canvas.clientWidth,
    height: canvas.clientHeight,
    scale: devicePixelRatio,
    t,
    appName: "Ultimate Karaoke",
    pictures,
    showPlayhead: false,
    showPaused: false,
  });

  function draw(frameMs: number) {
    waits = 0;
    if (isStopped) return;
    const at = performance.now();
    drawScreen(painter, screen, around(), coreNowSec());
    frames.push({ at, cost: performance.now() - at });
    if (frames.length > REMEMBERED) frames.shift();
    const goesOn = isMoving(screen, coreNowSec());
    monitor.drawn(frameMs, goesOn);
    if (goesOn) changed();
  }
  const changed = () => {
    waits ||= requestAnimationFrame(draw);
  };

  async function load(message: PicturesMessage) {
    newest = message;
    pictures = NONE;
    changed();
    const { songId } = message;
    // The address is the same for every song
    const background = message.hasBackground ? `${pictureOf("stage/background")}?${encodeURIComponent(songId ?? "")}` : null;
    const [first, second] = await Promise.all([songId && pictureOf(songId), background].map(loaded));
    if (newest !== message) return;
    pictures = {
      logo: null,
      cover: first ?? null,
      blurred: first ? blurPicture(painter, first) : null,
      background: second ?? null,
    };
    changed();
  }

  const channel = new Channel<unknown>();
  channel.onmessage = (message) => {
    const told = message as GameMessage | PicturesMessage;
    if (told.type === "pictures") return void load(told);
    // Only the TV label includes the part. History and the next lineup keep the singer's actual name.
    if (told.type === "score") {
      const rows = told.rows.map((row) => {
        const part = screen.song?.lanes.find((lane) => lane.info.playerId === row.playerId)?.info.voiceName;
        return part ? { ...row, name: [row.name || row.micName, part].join(" · ") } : row;
      });
      receive(screen, { ...told, rows });
    } else {
      receive(screen, told);
    }
    monitor.receive(told);
    // Everything the first second of singing needs, while there is time
    if (told.type === "stage" && told.state === "Preview") warmUp(painter, screen, around());
    changed();
  };

  const resized = new ResizeObserver(() => {
    canvas.width = Math.round(canvas.clientWidth * devicePixelRatio);
    canvas.height = Math.round(canvas.clientHeight * devicePixelRatio);
    changed();
  });
  resized.observe(canvas);
  // Nothing may be measured with another font
  void Promise.all([
    compareClocks(),
    ...[400, 600, 700].map((weight) => document.fonts.load(`${weight} 16px "Inter Variable"`)),
  ]).then(() => {
    if (!isStopped) void commands.watchGame(channel);
  });

  return (shownGame = {
    frames,
    screen,
    changed,
    isCodeAt: (x, y) => isCodeAt(screen, canvas.clientWidth, canvas.clientHeight, x, y),
    stop() {
      isStopped = true;
      cancelAnimationFrame(waits);
      resized.disconnect();
      shownGame = undefined;
    },
  });
}

async function loaded(address: string | null): Promise<Picture | null> {
  if (!address) return null;
  const image = new Image();
  image.src = address;
  try {
    await image.decode();
    return { image, width: image.naturalWidth, height: image.naturalHeight };
  } catch {
    return null;
  }
}
