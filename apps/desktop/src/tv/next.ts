/**
 * The TV between the songs (docs/ui, rules 1 and 8): which song comes next, who sings it into which microphone, and starting
 * it: by itself once every singer was heard in their microphone, at once with Enter or Start on a phone.
 */
import { createEffect, createRoot, createSignal } from "solid-js";
import {
  type FloorTake_Deserialize as FloorTake,
  type FloorWho,
  type PartySong_Deserialize as PartySong,
  type QueueEntry_Deserialize as QueueEntry,
  type Singer,
  commands,
} from "../bindings";
import { view } from "../app-state";
import { asksEnd, asksRemove } from "../party/sessions";
import { gameLayer } from "../game/state";
import { load, loadNext, party, playerInk, playerName } from "../party/state";
import { card, playOrPause } from "../sound/player";
import { type TextKey, t } from "../texts";
import { firstNames } from "./seats";

/** `lanes`: the plan, who takes which microphone; empty: nobody can sing it (no microphone is set up). */
export type Next = { song: PartySong; singers: readonly Singer[]; lanes: readonly FloorTake[]; entry: QueueEntry | null };

/** The song on stage while it waits for its start, else the first of the queue. */
export function upNext(): Next | undefined {
  const { stage, queue, floor } = party();
  if (stage.song && stage.state === "Loaded") {
    return { song: stage.song, singers: stage.singers, lanes: floor.lanes, entry: null };
  }
  const first = queue[0];
  return first && { song: first.song, singers: first.singers, lanes: floor.lanes, entry: first };
}

/** "Microphone 2", or the name it was given. */
export function micLabel(mic: number) {
  return party().floor.mics.find((it) => it.mic === mic)?.label || t("player.mic_name", mic);
}

/** A name of the evening, or an unnamed voice as its microphone. */
export function whoName(who: FloorWho) {
  return who.name ?? micLabel(who.voice!);
}

/** Who sings a song of the queue, as a phone or the host chose them; nobody chosen: whoever holds a microphone. */
export function queuedSingers(entry: QueueEntry): readonly { name: string; color: string }[] {
  if (entry.named.length) {
    return entry.named.map(({ who }) => ({ name: whoName(who), color: who.voice ? playerInk(who.voice) : "inherit" }));
  }
  return entry.who.players?.length ? entry.singers.map((s) => ({ name: singerName(s.playerId), color: playerInk(s.playerId) })) : [];
}

/** "Kuba, Ola": who was not heard yet; `undefined`: all were. */
export function waitedFor(lanes: readonly FloorTake[]): string | undefined {
  const { names, more } = firstNames(lanes.filter((take) => take.mic != null && !take.heard).map((take) => whoName(take.who)));
  if (!names) return undefined;
  return more ? t("tv.and_more", names, more) : names;
}

/** What comes after the next one. */
export const later = (): readonly QueueEntry[] => (upNext()?.entry ? party().queue.slice(1) : party().queue);

/** Nobody is singing yet, nothing is chosen: the TV asks for phones. */
export const isStart = () => !upNext() && !party().stage.loading;

export const singerName = playerName;

export function singerDifficulty(playerId: number) {
  const player = party().players.find(({ id }) => id === playerId);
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
  if (stage.song && stage.state === "Loaded") return playOrPause();
  if (!queue[0]) return;
  if ((await loadNext()) === "Loaded") setStartsWhenLoaded(true);
}

/**
 * Between songs the first of the queue is loaded by itself, so its picture runs behind the TV and it starts at once with
 * Enter, a phone or, later, the singers' voices. Only on the TV, with nothing on the stage; an entry that did not load is not
 * tried again, unless another song took its place.
 */
let triedEntry: number | null = null;

createRoot(() =>
  createEffect(
    () => {
      const { stage, queue } = party();
      const finished = stage.state === "Score" || (stage.state === "Idle" && !stage.song);
      const idle = finished && !stage.loading && stage.canLoad && gameLayer()?.isUp === false;
      return view() === "sing" && idle ? (queue[0]?.id ?? null) : null;
    },
    (first) => {
      if (first === null || first === triedEntry) return;
      triedEntry = first;
      void load({ Ahead: first }).then((answer) => {
        const { stage } = party();
        const isOther = !!stage.loading || (stage.state !== "Idle" && stage.state !== "Score");
        if (answer === "Cancelled" && isOther && triedEntry === first) triedEntry = null;
      });
    },
  ),
);

/**
 * The microphones stay open between songs in every place but the Workshop. Also under an evening that has just ended: its page
 * stays on the TV while the next singers take a microphone and a phone.
 */
createRoot(() =>
  createEffect(
    () => view() !== "workshop",
    (on) => void commands.listenBetweenSongs(on).catch(() => {}),
  ),
);

/**
 * Every singer was heard in their microphone: the loaded song starts by itself. Once each time it becomes so; Enter and Start
 * on a phone start it without waiting. Not over an evening that has just ended: its page stays until somebody goes elsewhere.
 */
createRoot(() =>
  createEffect(
    () => {
      const { stage, floor } = party();
      const isCovered = asksEnd() || !!asksRemove();
      return view() === "sing" && !isCovered && stage.state === "Loaded" && !!stage.song && !stage.loading && floor.mayStart && !!card()?.canPlay;
    },
    (ready) => {
      if (ready && !startsWhenLoaded()) playOrPause();
    },
    { defer: true },
  ),
);
