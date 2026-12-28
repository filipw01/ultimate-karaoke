/** The place "Songs" (packages/sofa, songs-page.tsx) with what the app knows and does. */
import { type Listening, type MicMark, type Named, type Person, type PlaceHost, SongsPlace } from "@uk/sofa";
import { page, setView, target } from "../app-state";
import { type FloorWho, type NamedSinger, type QueueEntry_Deserialize as QueueEntry, type SongRow, commands } from "../bindings";
import { KeptVersions } from "../creator/versions";
import { edit, openAdd } from "../creator/state";
import { addFolder } from "../panels/sources";
import { activePlayers, failures, load, party, playerColor } from "../party/state";
import { atFootEnd, go, onBack } from "../shell/places";
import { coreNowSec } from "../sound/clock";
import { heard } from "../sound/player";
import { t } from "../texts";
import { micLabel, whoName } from "../tv/next";
import { pictureOf } from "./picture";
import { changeMark, changeQuery, isAvailable, markOf, numbers, query, result, rowCount, rows, scanning, select, selectedRow, songAt, songById, sources } from "./state";

const holderOf = (mic: number) => party().floor.mics.find((one) => one.mic === mic)?.holder;
const asWho = (who: FloorWho): Person["who"] => (who.name !== undefined ? { name: who.name } : { voice: who.voice! });

const markOfMic = (mic: number | undefined) =>
  mic === undefined ? {} : { color: playerColor(mic), mark: party().players.find((player) => player.id === mic)?.mark as MicMark | undefined };

function people(): readonly Person[] {
  const micOf = new Map(party().floor.mics.flatMap((one) => (one.holder?.name ? [[one.holder.name, one.mic] as const] : [])));
  return [
    ...party().evening.map((name) => ({ who: { name }, name, ...markOfMic(micOf.get(name)) })),
    ...activePlayers().filter((id) => !holderOf(id)?.name).map((id) => ({ who: { voice: id }, name: micLabel(id), ...markOfMic(id) })),
  ];
}

/** As a phone or a name on this page chose them, else as the host chose microphones. */
function singersOf(entry: QueueEntry): readonly Named[] {
  if (entry.named.length) return entry.named.map(({ who, voice }) => ({ who: asWho(who), voice: voice ?? null }));
  if (!entry.who.players?.length) return [];
  return entry.singers.map(({ playerId, voice }) => {
    const name = holderOf(playerId)?.name;
    return { who: name ? { name } : { voice: playerId }, voice: entry.song.isDuet && voice >= 0 ? voice : null };
  });
}

const chosen = (singers: readonly Named[]) => singers.map(({ who, voice }) => ({ who, voice: voice ?? null }) as NamedSinger);

/** On the way to the stage one is at Sing, where the song shows that it loads. */
async function toStage(songId: string, singers: readonly Named[]) {
  if (!party().stage.canLoad) return void (await load({ Library: songId }));
  const entry = singers.length ? await commands.nameSingers(songId, null, chosen(singers), true) : undefined;
  const loaded = load(entry === undefined ? { Library: songId } : { Queue: entry }, true);
  let isOver = false;
  void loaded.finally(() => (isOver = true));
  while (!isOver && !party().stage.loading) await new Promise((done) => setTimeout(done, 20));
  if (!isOver) go("sing");
  const answer = await loaded;
  if (answer === "Loaded") return go("sing");
  // It was put there for this alone
  if (entry !== undefined && party().queue.some((one) => one.id === entry)) await commands.removeFromQueue(entry);
}

function listening(): Listening | undefined {
  const now = heard();
  if (!now?.song) return undefined;
  const { positionSec, atCoreSec, lengthSec, isPlaying, isLoading } = now;
  return {
    id: now.song.id, isLoading, isPlaying, lengthSec,
    positionSec: () => Math.min(lengthSec || Infinity, positionSec + (isPlaying ? Math.max(0, coreNowSec() - atCoreSec) : 0)),
  };
}

const host: PlaceHost = {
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
  songDetails: commands.songDetails,
  pictureOf,
  showSongInFolder: commands.showSongInFolder,
  openSongOnUsdb: commands.openSongOnUsdb,
  openSongOnYoutube: commands.openSongOnYoutube,
  async edit(row) {
    const song = songById(row.id);
    if (!song) return;
    go("workshop");
    await edit(song);
  },
  addFolder,
  party,
  activePlayers,
  mostSingers: () => Math.max(4, party().players.length),
  playerName: (id) => {
    const holder = holderOf(id);
    return holder ? whoName(holder) : micLabel(id);
  },
  setNewSongsFor: commands.setNewSongsFor,
  moveInQueue: commands.moveInQueue,
  removeFromQueue: commands.removeFromQueue,
  clearQueue: commands.clearQueue,
  acceptRequest: commands.acceptRequest,
  dismissRequest: commands.dismissRequest,
  songById,
  anySong(not) {
    const songs = rows().filter((song) => song.id !== not && isAvailable(song) && !markOf(song.id).broken && !markOf(song.id).blacklisted && !song.isDraft);
    return songs[Math.floor(Math.random() * songs.length)]?.id;
  },
  make(search) {
    go("workshop", { page: "list" });
    openAdd([], search);
  },
  people,
  addPerson: commands.addSinger,
  singersOf: (entry) => singersOf(entry as QueueEntry),
  setSingers: (entry, singers) =>
    singers.length ? commands.nameSingers(entry.song.id, entry.id, chosen(singers), false) : commands.setWhoSings(entry.id, { players: [] }),
  addSong: (songId, singers) => (singers.length ? commands.nameSingers(songId, null, chosen(singers), false) : commands.enqueue(songId, null)),
  singNow: toStage,
  listening,
  async listen(songId, fromSec) {
    const answer = await commands.listenToSong(songId);
    if (typeof answer === "object" && answer.Failed !== undefined) throw new Error(answer.Failed.map((why) => why.text).join("\n"));
    if (answer === "Loaded" && fromSec) await commands.seekPreview(fromSec);
  },
  pauseOrPlay: () => void commands.togglePreview(),
  seek: (sec) => void commands.seekPreview(sec),
  stopListening: () => heard()?.song && void commands.closePreview(),
  versions: (song, restored) => <KeptVersions song={song as SongRow} restored={restored} />,
};

/** What the list shows, at the end of the foot. */
function FootText() {
  const text = () => {
    const scan = scanning();
    if (scan) return t("sources.scanning", scan.songs, scan.files);
    const { search, sortBy, descending, rating, language: spoken, genre, tag, sourceIds } = query();
    if (search || rating || spoken || genre || tag || sourceIds) return t("songs.found", rowCount(), result()?.total ?? 0);
    return sortBy === "Title" && !descending ? t("songs.a_to_z", rowCount()) : t("songs.found", rowCount(), result()?.total ?? 0);
  };
  return <span class="foot-text">{text()}</span>;
}

export function SongsHere() {
  atFootEnd(() => <FootText />);
  const opened = () => {
    const { song, isSurprise } = target("songs");
    return song ? { id: song, isSurprise: !!isSurprise } : undefined;
  };
  return <SongsPlace page={page} host={host} opened={opened()} open={(song) => setView("songs", { song: song?.id, isSurprise: song?.isSurprise })} onBack={onBack} />;
}
