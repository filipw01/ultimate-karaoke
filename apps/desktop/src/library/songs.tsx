/** The library and queue share their queries, rows and edits with the Workshop and phones. */
import { Songs, type SongsHost, type WorkshopTable } from "@uk/sofa";
import { page, settings, setView, setPanel, openSettings } from "../app-state";
import { type SongRow, commands } from "../bindings";
import { CreatorBar } from "../creator/creator";
import { StatusCell } from "../creator/status";
import { TextsProgress } from "../panels/usdb";
import { edit } from "../creator/state";
import { activePlayers, enqueue, failures, party } from "../party/state";
import { addFolder } from "../panels/sources";
import { t } from "../texts";
import { MusicLine } from "../tv/music";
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
  isSelected,
  select,
  selectMore,
  selectedRow,
  setMenu,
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
  playerName: (id) => party().floor.mics.find((mic) => mic.mic === id)?.holder?.name ?? micLabel(id),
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
  shortcuts: () => openSettings("shortcuts"),
  music: () => <MusicLine />,
  get session() {
    return { label: t("panel.Sessions"), open: () => setPanel("Sessions") };
  },
};

export function SongLibrary() {
  return (
    <section class="songs-frame">
      <Songs page={page} host={host} />
    </section>
  );
}

/** The Workshop's songs: the same table, with what the engine does with each song, and the Workshop's bar. */
const workshopTable: WorkshopTable = {
  bar: () => <CreatorBar />,
  status: {
    get label() {
      return t("column.status");
    },
    cell: (song) => <StatusCell song={song as SongRow} />,
  },
  open: (song) => void edit(song as SongRow),
  isSelected,
  selectMore,
  menu: (song, x, y) => setMenu({ song: song as SongRow, x, y }),
  footer: () => <TextsProgress />,
};

export function WorkshopSongs() {
  return <Songs page={page} host={host} workshop={workshopTable} />;
}
