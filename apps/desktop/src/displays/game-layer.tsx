/** Single-screen mode: the game fills the DJ's window for each song. */
import { Show, onSettled } from "solid-js";
import { commands } from "../bindings";
import { type TextKey, t } from "../texts";
import { showGame } from "./game";
import { openWindowForGame } from "./holes";
import { displays } from "./state";

export function GameLayer() {
  return (
    <Show when={displays()?.hasGameLayer}>
      <Game />
    </Show>
  );
}

function Game() {
  let canvas!: HTMLCanvasElement;
  onSettled(() => {
    const game = showGame(canvas, (key) => t(key as TextKey));
    openWindowForGame(true);
    return () => {
      game.stop();
      openWindowForGame(false);
      void commands.stopWatchingGame();
    };
  });
  return (
    <div class="game-layer">
      <canvas ref={canvas} />
    </div>
  );
}
