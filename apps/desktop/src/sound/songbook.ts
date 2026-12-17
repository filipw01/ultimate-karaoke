/** The guests' songbook in the page. */
import type { SongbookHost } from "@uk/dj-panels";
import { createSignal, flush } from "solid-js";
import { attempt, hostOf } from "../app-state";
import { isSinging } from "../party/state";
import { type SongbookChanged_Serialize as SongbookChanged, type SongbookSwitch, commands, events } from "../bindings";

const [songbook, setSongbook] = createSignal<SongbookChanged | undefined>(undefined);
const [wantsCode, setWantsCode] = createSignal(false);
export { songbook };

/** The code fills the DJ's window. It is over when a song begins, and nobody can open the songbook any more without one. */
export const isCodeFullScreen = () => wantsCode() && !!songbook()?.qr && !isSinging();
export const closeCode = () => void setWantsCode(false);

/** Guests can open it now: the sidebar's button is green. */
export const isSongbookOpen = () => !!songbook()?.qr;

export async function startSongbook() {
  const show = (next: SongbookChanged | null) => {
    if (next) setSongbook(next);
    flush();
  };
  await events.songbookChanged.listen(({ payload }) => show(payload as SongbookChanged));
  show((await attempt(commands.songbook())) ?? null);
}

const turn = (what: SongbookSwitch) => (on: boolean) => commands.switchSongbook(what, on);

export const songbookHost = hostOf<SongbookHost>({
  start: () => commands.switchSongbook("Running", true),
  stop: () => commands.switchSongbook("Running", false),
  setPublic: turn("Public"),
  setPinEnabled: turn("Pin"),
  regeneratePin: commands.newSongbookPin,
  setRequestsOpen: turn("Requests"),
  setAutoStart: turn("AutoStart"),
  // On the displays once uk-app has the switch for them; until then on this window
  setCodeFullScreen: async (on) => void setWantsCode(on),
  setPort: commands.setSongbookPort,
});
