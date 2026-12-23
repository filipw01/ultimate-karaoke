/** YouTube may take this computer for a robot. Then the songs that still need their video wait in one line, and its first one asks again by itself. */
import { createSignal, flush } from "solid-js";
import { attempt } from "../app-state";
import { type YoutubeLine_Serialize as YoutubeLine, commands, events } from "../bindings";

/** `at`: when it asks again, in ms since 1970; undefined while nobody waits for that. */
const [youtubeLine, setLine] = createSignal<YoutubeLine & { at?: number }>({ waitSec: null, sessions: [], songs: [], orders: [] });
/** Somebody has just said "Ask now": not again for a minute, or YouTube only gets more suspicious. */
const [justAsked, setJustAsked] = createSignal(false);
export { justAsked, youtubeLine };
export const orderOf = (session: string) => youtubeLine().orders.find((one) => one.session === session);

export async function startYoutubeLine() {
  await events.youtubeLineChanged.listen(({ payload }) => show(payload as YoutubeLine));
  const line = await attempt(commands.youtubeLine());
  if (line) show(line);
}

function show(line: YoutubeLine) {
  setLine({ ...line, ...(line.waitSec !== null && { at: Date.now() + line.waitSec * 1000 }) });
  flush();
}

const REST_MS = 60_000;

export function askNow() {
  if (justAsked()) return;
  setJustAsked(true);
  setTimeout(() => setJustAsked(false), REST_MS);
  void attempt(commands.askYoutubeNow());
}
