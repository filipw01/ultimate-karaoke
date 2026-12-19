/**
 * The game fills the window for each song, from "Get ready" until the scores have been seen, and while the sync test
 * flashes. Its keys and its mouse are its own, as in Ultrastar DJ's `DjWindow`: nothing typed reaches what is below it.
 * Over a running song there is nothing (docs/ui, rule 2); Esc pauses, and the pause screen has the buttons.
 */
import { Show, createEffect, onSettled } from "solid-js";
import { attempt, view } from "../app-state";
import { commands } from "../bindings";
import { audio, outputHost } from "../sound/audio";
import { card, playerHost, turnVolume } from "../sound/player";
import { isCodeFullScreen } from "../sound/songbook";
import { type TextKey, language, t } from "../texts";
import { PauseScreen, resume } from "../tv/pause";
import { showGame } from "./game";
import { openWindowForGame } from "./holes";
import { gameLayer } from "./state";

/** Of the sync test's fader and button. */
const TEST_KEYS = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown", "Home", "End", "Tab", "Enter", " "];

/** With no song on: it cannot start while one runs. */
const isSyncTest = () => !gameLayer()?.isUp && !!audio()?.output.syncTestRuns;

export function GameLayer() {
  return (
    <Show when={gameLayer()?.isUp || isSyncTest()}>
      <Game />
    </Show>
  );
}

const state = () => card()?.state;
const isSong = () => state() === "Playing" || state() === "Paused";
const backToTv = () => void attempt(commands.backToTv());

/** A running song pauses, a paused one goes on, the scores give way to what comes next. Before the first note it stops. */
function escape() {
  if (state() === "Score") backToTv();
  else if (state() === "Playing") void attempt(playerHost.pause());
  else if (state() === "Paused") resume();
  else if (state() === "Preview") void attempt(playerHost.home());
  else if (state() === "Countdown") void attempt(playerHost.stop());
}

function Game() {
  let layer!: HTMLDivElement;
  let canvas!: HTMLCanvasElement;
  function onKey(event: KeyboardEvent) {
    // The songbook's code over the window has had it already, or a dialog has its own, or the settings lie over it
    if (event.defaultPrevented || isCodeFullScreen() || document.querySelector("dialog[open]") || view() === "settings") return;
    // Ctrl and the rest do what they do elsewhere
    if (event.ctrlKey || event.metaKey) return;
    if (isSyncTest() && TEST_KEYS.includes(event.key)) return;
    event.stopImmediatePropagation();
    event.preventDefault();
    if (event.type === "keyup") return;
    if (isSyncTest()) return void (event.key === "Escape" && attempt(commands.stopSyncTest()));
    if (event.key === "Escape" && !event.repeat) escape();
    if (event.key === "Enter" && !event.repeat && state() === "Score") backToTv();
    // The pause screen's buttons take Tab and Enter
    if (state() === "Paused" && (event.key === "Tab" || event.key === "Enter")) return void pauseKey(event);
    if (!isSong()) return;
    if (event.key === " " && !event.repeat) void attempt(state() === "Playing" ? playerHost.pause() : playerHost.resume());
    else if (event.key === "ArrowUp" || event.key === "ArrowDown") turnVolume("Game", event.key === "ArrowUp");
    else if (event.key === "ArrowRight" && !event.repeat)
      void attempt(event.shiftKey ? playerHost.skipToLyrics() : playerHost.skipForward());
  }

  /** Tab moves between the pause screen's buttons, Enter presses the one that has the focus. */
  function pauseKey(event: KeyboardEvent) {
    const buttons = [...layer.querySelectorAll<HTMLButtonElement>(".tv-pause button")];
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "Enter") return void buttons[Math.max(at, 0)]?.click();
    buttons[(at + (event.shiftKey ? -1 : 1) + buttons.length) % buttons.length]?.focus();
  }

  function click(event: MouseEvent) {
    if (isSyncTest()) return;
    if (game?.isCodeAt(event.clientX, event.clientY)) void attempt(commands.showSongbookCode(true));
    else if (state() === "Score") backToTv();
  }

  let game: ReturnType<typeof showGame> | undefined;
  // A stationary score screen otherwise waits for the next message from the core.
  createEffect(language, () => game?.changed());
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
      for (const type of ["keydown", "keyup"] as const) window.removeEventListener(type, onKey, true);
      void commands.stopWatchingGame();
    };
  });
  return (
    <div
      class={["game-layer", { "hides-pointer": state() !== "Score" && state() !== "Paused" && !isSyncTest() }]}
      ref={(element) => (layer = element)}
      onClick={click}
    >
      <canvas ref={(element) => (canvas = element)} />
      <Show when={isSyncTest() && audio()}>
        {(audio) => (
          <div class="game-bar">
            <div class="game-bar-card">
              <label>
                <span>{t("sound.latency")}</span>
                <strong>{audio().output.latencyMs} ms</strong>
                <input
                  ref={(field) => queueMicrotask(() => field.focus())}
                  type="range"
                  min="0"
                  max="800"
                  value={audio().output.latencyMs}
                  onInput={(e) => void attempt(outputHost.setLatency(e.currentTarget.valueAsNumber))}
                />
              </label>
              <button type="button" class="uks-button white" onClick={() => void attempt(outputHost.stopSyncTest())}>
                {t("sound.stop_sync")}
              </button>
            </div>
          </div>
        )}
      </Show>
      <Show when={!isSyncTest() && state() === "Paused"}>
        <PauseScreen />
      </Show>
    </div>
  );
}
