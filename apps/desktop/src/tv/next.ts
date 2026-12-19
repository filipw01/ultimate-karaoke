/**
 * The TV between the songs (docs/ui, rules 1 and 8): which song comes next, who sings it, and starting it with Enter. With
 * today's players; the microphone plan of step S2 takes their place.
 */
import { createEffect, createRoot, createSignal } from "solid-js";
import { attempt } from "../app-state";
import type { PartySong_Deserialize as PartySong, QueueEntry_Deserialize as QueueEntry, Singer } from "../bindings";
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

/** Enter was pressed while the next song still loads: it starts as soon as it can. */
const [startsWhenLoaded, setWanted] = createSignal(false);
export { startsWhenLoaded };
/** The load has begun since Enter: when it is over without a song, nothing starts. */
let seenLoading = false;
const setStartsWhenLoaded = (wanted: boolean) => {
  seenLoading = wanted && !!party().stage.loading;
  setWanted(wanted);
};

createRoot(() =>
  createEffect(
    () => [startsWhenLoaded(), party().stage.state, !!party().stage.loading, !!card()?.canPlay] as const,
    ([wanted, state, loading, canPlay]) => {
      if (!wanted) return;
      if (loading) return void (seenLoading = true);
      if (state === "Loaded" && canPlay) {
        setStartsWhenLoaded(false);
        playOrPause();
      } else if (seenLoading) {
        // It did not load: why has been told
        setStartsWhenLoaded(false);
      }
    },
    { defer: true },
  ),
);

/** Enter on the TV: the loaded song starts, else the first of the queue is loaded and then starts. */
export async function startNext() {
  const { stage } = party();
  if (stage.loading) return setStartsWhenLoaded(true);
  if (stage.song && stage.state === "Loaded") return playOrPause();
  if (stage.state === "Preview") return playOrPause();
  if (!party().queue[0]) return;
  setStartsWhenLoaded(true);
  await attempt(Promise.resolve(loadNext()));
}
