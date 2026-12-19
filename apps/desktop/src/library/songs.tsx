/** The library and queue share their queries, rows and edits with the Workshop and phones. */
import { Songs, type SongsHost } from "../../../../packages/sofa/src/index";
import { page, settings, setView, setPanel, setShortcutsOpen } from "../app-state";
import { commands } from "../bindings";
import { edit } from "../creator/state";
import { activePlayers, enqueue, failures, party } from "../party/state";
import { addFolder } from "../panels/sources";
import { t } from "../texts";
import { micLabel } from "../tv/next";
import { pictureOf } from "./picture";
import {
  changeMark,
  changeQuery,
  markOf,
  numbers,
  query,
  result,
  rowCount,
  scanning,
  select,
  selectedRow,
  songAt,
  songById,
  sources,
} from "./state";

const host: SongsHost = {
  columns: () => settings().columns,
  query,
  changeQuery,
  sources,
  result,
  scanning,
  rowCount,
  songAt,
  selectedRow,
  select,
  markOf,
  changeMark,
  numbers,
  failures,
  pictureOf,
  addFolder,
  songDetails: commands.songDetails,
  showSongInFolder: commands.showSongInFolder,
  openSongOnUsdb: commands.openSongOnUsdb,
  openSongOnYoutube: commands.openSongOnYoutube,
  async edit(row) {
    const song = songById(row.id);
    if (!song) return;
    setView("workshop");
    await edit(song);
  },
  party,
  activePlayers,
  playerName: micLabel,
  enqueue(song, ids) {
    const chosen = party().newSongsFor;
    const defaults = ids?.length === chosen.length && ids.every((id, i) => id === chosen[i]);
    return enqueue(song, defaults ? undefined : ids);
  },
  setNewSongsFor: commands.setNewSongsFor,
  setWhoSings: commands.setWhoSings,
  moveInQueue: commands.moveInQueue,
  removeFromQueue: commands.removeFromQueue,
  clearQueue: commands.clearQueue,
  acceptRequest: commands.acceptRequest,
  dismissRequest: commands.dismissRequest,
  shortcuts: () => setShortcutsOpen(true),
  get session() {
    return { label: t("panel.Sessions"), open: () => setPanel("Sessions") };
  },
};

export function SongLibrary() {
  return (
    <section style={{ height: "100dvh" }}>
      <Songs page={page} host={host} />
    </section>
  );
}
