/**
 * The TV between the songs (docs/ui, rules 1 and 8): which song comes next, who sings it, and starting it with Enter. With
 * today's players; the microphone plan of step S2 takes their place.
 */
import { createEffect, createRoot, createSignal } from "solid-js";
import type { PartySong_Deserialize as PartySong, QueueEntry_Deserialize as QueueEntry, Singer } from "../bindings";
import { view } from "../app-state";
import { gameLayer } from "../game/state";
import { loadNext, party } from "../party/state";
import { audio } from "../sound/audio";
import { card, playOrPause } from "../sound/player";
import { type TextKey, t } from "../texts";

export type Next = { song: PartySong; singers: readonly Singer[]; entry: QueueEntry | null };

/** The song on stage while it waits for its start, else the first of the queue. */
export function upNext(): Next | undefined {
  const { stage, queue } = party();
  if (stage.song && (stage.state === "Loaded" || stage.state === "Preview")) return { song: stage.song, singers: stage.singers, entry: null };
  const first = queue[0];
  return first && { song: first.song, singers: first.singers, entry: first };
}

/** What comes after the next one. */
export const later = (): readonly QueueEntry[] => (upNext()?.entry ? party().queue.slice(1) : party().queue);

/** Nobody is singing yet, nothing is chosen: the TV asks for phones. */
export const isStart = () => !upNext() && !party().stage.loading;

export function singerName(playerId: number) {
  const player = audio()?.input.players.find(({ id }) => id === playerId);
  return player?.name || t("player.name", playerId);
}

export function singerDifficulty(playerId: number) {
  const player = audio()?.input.players.find(({ id }) => id === playerId);
  return player ? t(`difficulty.${player.difficulty}` as TextKey) : "";
}

/**
 * Enter was pressed and the song is on its way: it starts as soon as the player has it. The stage's state comes from the
 * player after the load has ended, so "loading is over and the state is not Loaded yet" is not a failure: a load that
 * failed leaves no song on the stage.
 */
const [startsWhenLoaded, setStartsWhenLoaded] = createSignal(false);
export { startsWhenLoaded };

createRoot(() =>
  createEffect(
    () => {
      const { stage } = party();
      return [startsWhenLoaded(), stage.state, !!stage.loading, !!stage.song, !!card()?.canPlay] as const;
    },
    ([wanted, state, loading, hasSong, canPlay]) => {
      if (!wanted || loading) return;
      // It did not load: why has been told
      if (!hasSong) return void setStartsWhenLoaded(false);
      if (state === "Loaded" && canPlay) {
        setStartsWhenLoaded(false);
        playOrPause();
      } else if (state !== "Idle" && state !== "Loaded") {
        // It was started, or stopped, some other way
        setStartsWhenLoaded(false);
      }
    },
    { defer: true },
  ),
);

/** Enter on the TV: the loaded song starts, else the first of the queue is loaded and then starts. */
export async function startNext() {
  const { stage, queue } = party();
  if (stage.loading) return void setStartsWhenLoaded(true);
  if ((stage.song && stage.state === "Loaded") || stage.state === "Preview") return playOrPause();
  if (!queue[0]) return;
  if ((await loadNext()) === "Loaded") setStartsWhenLoaded(true);
}

/**
 * Between songs the first of the queue is loaded by itself, so its picture runs behind the TV and it starts at once with
 * Enter, a phone or, later, the singers' voices. Only on the TV, with nothing on the stage; an entry that did not load is not
 * tried again.
 */
let triedEntry: number | null = null;

createRoot(() =>
  createEffect(
    () => {
      const { stage, queue } = party();
      const idle = stage.state === "Idle" && !stage.song && !stage.loading && stage.canLoad && !gameLayer()?.isUp;
      return view() === "sing" && idle ? (queue[0]?.id ?? null) : null;
    },
    (first) => {
      if (first === null || first === triedEntry) return;
      triedEntry = first;
      void loadNext();
    },
  ),
);
