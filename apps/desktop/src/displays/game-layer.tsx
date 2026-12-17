/**
 * The game fills the window for each song, from "Get ready" until back to the DJ, and while the sync test flashes. Its keys
 * and its mouse are its own, as in Ultrastar DJ's `DjWindow`: nothing typed reaches what is below it.
 */
import { GameBar, SyncTestBar } from "@uk/dj-panels";
import { Show, createMemo, createSignal, onSettled } from "solid-js";
import { attempt, page } from "../app-state";
import { commands } from "../bindings";
import { audio, outputHost } from "../sound/audio";
import { card, playerHost, stageView, turnVolume } from "../sound/player";
import { isCodeFullScreen } from "../sound/songbook";
import { type TextKey, t } from "../texts";
import { showGame } from "./game";
import { openWindowForGame } from "./holes";
import { displays } from "./state";

const BAR_STAYS_MS = 3000;
/** Of the sync test's fader and button. */
const TEST_KEYS = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown", "Home", "End", "Tab", "Enter", " "];

/** With no song on: it cannot start while one runs. */
const isSyncTest = () => !displays()?.isUp && !!audio()?.output.syncTestRuns;

export function GameLayer() {
  return (
    <Show when={displays()?.isUp || isSyncTest()}>
      <Game />
    </Show>
  );
}

const state = () => card()?.state;
const isSong = () => state() === "Playing" || state() === "Paused";
const backToDj = () => void attempt(commands.backToDj());

/** Off it goes: a song to its scores, the scores to the DJ. Before the first note there are no scores. */
function escape() {
  if (state() === "Score") backToDj();
  else if (state() === "Preview") void attempt(playerHost.home());
  else if (card()?.canStop || state() === "Countdown") void attempt(playerHost.stop());
}

function Game() {
  let layer!: HTMLDivElement;
  let canvas!: HTMLCanvasElement;
  const [barIsWanted, setBarWanted] = createSignal(false);
  const view = createMemo(() => card() && stageView(card()!));
  let still = 0;

  function moved() {
    setBarWanted(true);
    clearTimeout(still);
    still = setTimeout(function rest() {
      // Not while the DJ is about to press a button
      if (layer.querySelector("button:hover, .ukd-fader:hover")) still = setTimeout(rest, BAR_STAYS_MS);
      else setBarWanted(false);
    }, BAR_STAYS_MS);
  }

  function onKey(event: KeyboardEvent) {
    // The songbook's code over the window has had it already, or a dialog has its own
    if (event.defaultPrevented || isCodeFullScreen() || document.querySelector("dialog[open]")) return;
    // Ctrl and the rest do what they do elsewhere
    if (event.ctrlKey || event.metaKey) return;
    if (isSyncTest() && TEST_KEYS.includes(event.key)) return;
    event.stopImmediatePropagation();
    event.preventDefault();
    if (event.type === "keyup") return;
    if (isSyncTest()) return void (event.key === "Escape" && attempt(commands.stopSyncTest()));
    if (event.key === "Escape" && !event.repeat) escape();
    if (!isSong()) return;
    if (event.key === " " && !event.repeat) void attempt(state() === "Playing" ? playerHost.pause() : playerHost.resume());
    else if (event.key === "ArrowUp" || event.key === "ArrowDown") turnVolume("Game", event.key === "ArrowUp"), moved();
    else if (event.key === "ArrowRight" && !event.repeat) {
      void attempt(event.shiftKey ? playerHost.skipToLyrics() : playerHost.skipForward());
      moved();
    }
  }

  function click(event: MouseEvent) {
    if (isSyncTest()) return;
    if (game?.clickAt(event.clientX, event.clientY) === "open") void attempt(commands.showSongbookCode(true));
    else if (state() === "Score") backToDj();
  }

  let game: ReturnType<typeof showGame> | undefined;
  onSettled(() => {
    game = showGame(canvas, (key) => t(key as TextKey));
    openWindowForGame(true);
    // A button behind it would answer the keys
    const focused = document.activeElement;
    if (focused instanceof HTMLElement && !layer.contains(focused)) focused.blur();
    for (const type of ["keydown", "keyup"] as const) window.addEventListener(type, onKey, true);
    return () => {
      game?.stop();
      openWindowForGame(false);
      clearTimeout(still);
      for (const type of ["keydown", "keyup"] as const) window.removeEventListener(type, onKey, true);
      void commands.stopWatchingGame();
    };
  });
  return (
    <div
      class={["game-layer", { "hides-pointer": !barIsWanted() && state() !== "Score" && !isSyncTest() }]}
      ref={(element) => (layer = element)} onPointerMove={moved} onClick={click}
    >
      <canvas ref={(element) => (canvas = element)} />
      <Show when={isSyncTest() && audio()}>
        {(audio) => (
          <div class="game-bar">
            <SyncTestBar page={page} view={audio().output} host={outputHost} />
          </div>
        )}
      </Show>
      <Show when={!isSyncTest() && (barIsWanted() || state() === "Score")}>
        <Show when={view()}>
          {(view) => (
            <div class="game-bar" onClick={(event) => event.stopPropagation()}>
              <GameBar page={page} view={view()} volume={audio()?.output.game.gain ?? 1} host={playerHost} backToDj={backToDj} />
            </div>
          )}
        </Show>
      </Show>
    </div>
  );
}
