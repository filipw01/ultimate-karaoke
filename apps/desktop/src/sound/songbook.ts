/** The guests' songbook in the page. */
import type { SongbookHost } from "@uk/dj-panels";
import { createSignal, flush } from "solid-js";
import { attempt, hostOf } from "../app-state";
import { displays } from "../displays/state";
import { type SongbookChanged_Serialize as SongbookChanged, type SongbookSwitch, commands, events } from "../bindings";

const [songbook, setSongbook] = createSignal<SongbookChanged | undefined>(undefined);
export { songbook };

/** The code fills the displays. The core closes it: at the countdown, with the songbook and with the last display. */
export const isCodeFullScreen = () => !!displays()?.isCodeFullScreen && !!songbook()?.qr;
export const closeCode = () => void attempt(commands.showSongbookCode(false));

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

const calls = {
  start: () => commands.switchSongbook("Running", true),
  stop: () => commands.switchSongbook("Running", false),
  // There is no public link; the panel still has a switch for it
  setPublic: () => Promise.resolve(null),
  setPinEnabled: turn("Pin"),
  regeneratePin: commands.newSongbookPin,
  setRequestsOpen: turn("Requests"),
  setAutoStart: turn("AutoStart"),
  setCodeFullScreen: commands.showSongbookCode,
  setPort: commands.setSongbookPort,
};
export const songbookHost = hostOf<SongbookHost>(calls);
