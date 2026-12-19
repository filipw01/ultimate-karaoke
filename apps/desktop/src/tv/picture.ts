/**
 * The next song's picture behind the TV between songs (docs/ui, tv-microphones.html, second screen). The song waits for its
 * start loaded; the core runs its picture from where the song begins, silent, below the page, which is open for it. The
 * TV's own ground stays until the first frame is out and then fades away; a song without a picture keeps it.
 */
import { createEffect, createRoot, createSignal } from "solid-js";
import { view } from "../app-state";
import { type Picture, commands, events } from "../bindings";
import { openWindowForGame } from "../game/holes";
import { gameLayer } from "../game/state";
import { party } from "../party/state";

const [picture, setPicture] = createSignal<Picture>("Waiting");
export { picture };

export async function startPictures() {
  await events.pictureChanged.listen(({ payload }) => setPicture(payload));
}

/** The TV between songs, with a song loaded that waits for its start. */
export const waitsWithPicture = () => view() === "sing" && party().stage.state === "Loaded" && !!party().stage.song;

/** A song begins: the game layer takes the window over, and gives it back after the song. */
const starts = () => ["Preview", "Countdown", "Playing", "Paused"].includes(party().stage.state) || !!gameLayer()?.isUp;

createRoot(() =>
  createEffect(waitsWithPicture, (waits) => {
    if (waits) {
      openWindowForGame(true);
      void commands.pictureAhead(true).then(setPicture, () => setPicture("None"));
    } else if (!starts()) {
      openWindowForGame(false);
      void commands.pictureAhead(false).catch(() => undefined);
    }
  }),
);
