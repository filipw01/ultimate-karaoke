/**
 * Over a paused song (docs/ui, rules 2 and 4): continue, from the start, skip the song, settings. Esc pauses a running
 * song, and Esc or Space here continues.
 */
import { createEffect, createRoot, createSignal, onSettled } from "solid-js";
import { attempt, setView, tip } from "../app-state";
import { commands, events } from "../bindings";
import { party } from "../party/state";
import { card, playerHost } from "../sound/player";
import { t } from "../texts";
import { Icon } from "../ui/icon";

export const resume = () => void attempt(playerHost.resume());

/** What follows when the stopped song has reached its scores: the TV, or the song again from its first note. */
const [afterStop, setAfterStop] = createSignal<"back" | "again" | undefined>(undefined);
createRoot(() =>
  createEffect(
    () => (card()?.state === "Score" ? afterStop() : undefined),
    (next) => {
      if (!next) return;
      setAfterStop(undefined);
      void attempt(next === "back" ? commands.backToTv() : playerHost.play());
    },
  ),
);

async function stopThen(next: "back" | "again") {
  setAfterStop(next);
  if ((await attempt(playerHost.stop())) === undefined) setAfterStop(undefined);
}

/** Stop and play: the song's "play again", from its first note. */
export const restart = () => stopThen("again");

/** Its scores are not shown: the TV goes on with what comes next. */
export const skip = () => stopThen("back");

/** A phone asks the song that runs to start again or to be skipped: done as from this screen. */
export function listenToPhones() {
  return events.phoneAsked.listen(({ payload }) => void (payload === "Settings" ? setView("settings") : payload === "Restart" ? restart() : skip()));
}

export function PauseScreen() {
  let first!: HTMLButtonElement;
  // Tab and Enter start from Continue
  onSettled(() => first.focus());
  // Clicks here are no clicks on the game
  return (
    <div class="tv-pause" onClick={(event) => event.stopPropagation()}>
      <p class="tv-kicker">{t("tv.paused")}</p>
      <h1>{party().stage.song?.title}</h1>
      <p class="tv-lead">{party().stage.song?.artist}</p>
      <div class="tv-pause-buttons">
        <button type="button" class="tv-big" data-do="continue" ref={(element) => (first = element)} onClick={resume}>
          <Icon name="play" />
          {t("tv.continue")}
        </button>
        <button type="button" class="tv-big" data-do="restart" onClick={() => void restart()}>
          <Icon name="restart" />
          {t("tv.restart")}
        </button>
        <button type="button" class="tv-big" data-do="skip" onClick={() => void skip()}>
          <Icon name="skipNext" />
          {t("tv.skip")}
        </button>
      </div>
      <button type="button" class="tv-gear" data-do="settings" aria-label={t("tv.row_settings")} title={tip(t("tv.row_settings"))} onClick={() => setView("settings")}>
        <Icon name="settings" />
      </button>
    </div>
  );
}
