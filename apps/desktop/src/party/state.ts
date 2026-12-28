/** The evening in the page: players, queue, requests and the song on stage, as the Rust side tells them. */

import { createEffect, createRoot, createSignal, flush } from "solid-js";
import { attempt, say, sayProblem } from "../app-state";
import { type Failure, type LoadFrom, type MusicView, type PartyChanged, type UsdbState, commands, events } from "../bindings";
import { latestOnly } from "../latest";
import { audio } from "../sound/audio";
import { language, t } from "../texts";

const [party, setParty] = createSignal<PartyChanged>({
  revision: -1, players: [], newSongsFor: [], queue: [], requests: [],
  stage: {
    state: "Idle", song: null, loading: null, guest: null, who: { players: [] }, singers: [], canLoad: false,
  },
  evening: [], floor: { mics: [], lanes: [], mayStart: false }, leftOver: false, phoneHelp: [],
});
/** Songs that could not be loaded, until they can again. */
const [failures, setFailures] = createSignal<ReadonlyMap<string, Failure>>(new Map());
/** The music between the songs; undefined without sound. */
const [music, setMusic] = createSignal<MusicView | undefined>(undefined);
const [usdb, setUsdb] = createSignal<UsdbState | undefined>(undefined);
/** "Who sings": of this entry of the queue, or of the song on stage (null). `after`: the host has seen it and closed it. */
const [whoOf, openWho] = createSignal<{ entryId: number | null; after?: () => Promise<void> } | undefined>(undefined);
/** A blacklisted song waits for the host's yes. */
const [toConfirm, setToConfirm] = createSignal<{ title: string; from: LoadFrom } | undefined>(undefined);
export { failures, music, openWho, party, setToConfirm, toConfirm, usdb, whoOf };

export const activePlayers = () => party().players.filter((player) => player.active).map((player) => player.id);
/** Who sings into this microphone: the one who holds it, else the microphone itself ("Microphone 2"), as the TV shows it. */
export const playerName = (id: number) => audio()?.input.players.find((p) => p.id === id)?.name || t("player.mic_name", id);
/** The core names the colours; tokens.css has them. */
export const playerColor = (id: number) => `var(--player-${party().players.find((player) => player.id === id)?.color ?? "blue"})`;
/** For letters: the dark colours have a lighter one. */
export const playerInk = (id: number) => {
  const color = party().players.find((player) => player.id === id)?.color ?? "blue";
  return `var(--player-${color}-ink, var(--player-${color}))`;
};
export const isSinging = () => ["Countdown", "Playing", "Paused"].includes(party().stage.state);

function show(next: PartyChanged) {
  if (next.revision < party().revision) return;
  setParty(next);
  flush();
}

const lookAtUsdb = latestOnly(async () => void setUsdb(await commands.usdbState()), sayProblem);
const lookAtFailures = latestOnly(
  async () => void setFailures(new Map((await commands.loadFailures()).map((failure) => [failure.songId, failure]))),
  sayProblem,
);

/** Some of it are sentences: asked again when the language changes. */
async function lookAtAll() {
  await attempt(Promise.all([commands.party().then(show), lookAtUsdb(), lookAtFailures()]));
}

export async function startParty() {
  await events.partyChanged.listen(({ payload }) => show(payload));
  await events.musicChanged.listen(({ payload }) => void setMusic(payload));
  await events.usdbChanged.listen(() => void lookAtUsdb());
  await events.failuresChanged.listen(() => void lookAtFailures());
  createRoot(() => createEffect(language, () => void lookAtAll(), { defer: true }));
  await lookAtAll();
  // What was told meanwhile is newer
  const heard = await attempt(commands.music());
  setMusic((now) => now ?? heard ?? undefined);
}

/** `players`: for these alone; without them for whoever new songs are for. */
export const enqueue = (songId: string, players?: number[]) => attempt(commands.enqueue(songId, players ?? null));

/** Puts a song on stage. */
/** Loads a song for the singers; the answer comes when it is loaded, or why not. */
export async function load(from: LoadFrom, confirmed = false) {
  if (!party().stage.canLoad) return void say("Info", () => t("transport.load_blocked"));
  const answer = await attempt(commands.loadSong(from, confirmed));
  // Why a song failed comes as an event
  if (typeof answer === "object" && answer.Blacklisted !== undefined) setToConfirm({ title: answer.Blacklisted, from });
  return answer;
}

export const loadNext = () => {
  const next = party().queue[0];
  return next && load({ Queue: next.id });
};
