/** TV transport and the Workshop's native video. */
import { createSignal, flush } from "solid-js";
import { attempt } from "../app-state";
import { type PlayerCard_Serialize as PlayerCard, type PreviewCard_Serialize as PreviewCard, commands, events } from "../bindings";
import { audio } from "./audio";
import { compareClocks } from "./clock";

const [card, setCard] = createSignal<PlayerCard | undefined>(undefined);
const [heard, setHeard] = createSignal<PreviewCard | undefined>(undefined);
/** The card is on the window. */
export { card, heard };

function show(next: PlayerCard) {
  if (next.revision < (card()?.revision ?? -1)) return;
  setCard(next);
  flush();
}

export async function startPlayers() {
  await events.playerCardChanged.listen(({ payload }) => show(payload as PlayerCard));
  await events.previewChanged.listen(({ payload }) => void setHeard(payload as PreviewCard));
  await attempt(compareClocks());
  const now = await attempt(commands.playerCard());
  if (now) show(now);
  setHeard((await attempt(commands.preview())) ?? undefined);
}

const press = (action: Parameters<typeof commands.transport>[0]) => () => commands.transport(action);
export const playerHost = {
  home: press("Home"),
  getReady: press("GetReady"),
  play: press("Play"),
  pause: press("Pause"),
  resume: press("Resume"),
  stop: press("Stop"),
  skipForward: press("SkipForward"),
  skipToLyrics: press("SkipToLyrics"),
};

export function playOrPause() {
  const now = card();
  if (now?.canPlay) void attempt(commands.transport(now.playButton));
}

export function turnVolume(of: "Game", up: boolean) {
  const output = audio()?.output;
  if (!output) return;
  const gain = Math.round(output.game.gain * 20 + (up ? 1 : -1)) / 20;
  void attempt(commands.setVolume(of, Math.min(1, Math.max(0, gain))));
}
