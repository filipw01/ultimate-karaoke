/** "All songs, to edit" (docs/ui/tv-workshop-list.html): the library's table with how far each song is, and what is done with the chosen ones. */
import { EditTable } from "@uk/sofa";
import { createMemo } from "solid-js";
import { attempt, page, settings, workshopTheme } from "../app-state";
import type { SongRow } from "../bindings";
import { changeQuery, chosenIds, isSelected, numbers, openDetails, query, result, rowCount, scanning, select, selectMore, selectedRow, setMenu, songAt, songById, sources } from "../library/state";
import { TextsProgress } from "../panels/usdb";
import { type TextKey, number, t } from "../texts";
import { canRegenerate } from "./add";
import type { Shown } from "./jobs";
import { browse, chosenJobs, counts, edit, openAdd, remove, setFixing, setShown, shown } from "./state";
import { StatusCell } from "./status";

const KINDS: { shown: Shown; label: TextKey }[] = [
  { shown: "all", label: "creator.all" },
  { shown: "drafts", label: "library.filter_drafts" },
  { shown: "queue", label: "creator.in_queue" },
  { shown: "attention", label: "creator.needs_attention" },
  { shown: "look", label: "creator.needs_a_look" },
];

const host = { columns: () => settings().columns, query, changeQuery: async (change: Parameters<typeof changeQuery>[0]) => void (await attempt(changeQuery(change))), sources, result, scanning, rowCount, songAt, selectedRow, select, numbers };

export function AllSongs() {
  const count = (of: Shown) => (of === "all" ? result()?.total : of === "drafts" ? result()?.drafts : counts()[of]);
  const kinds = () =>
    KINDS.filter((kind) => kind.shown !== "look" || shown() === "look" || counts().look > 0).map((kind) => ({
      id: kind.shown,
      label: t(kind.label),
      count: count(kind.shown) === undefined ? undefined : number(count(kind.shown)!),
      isOn: shown() === kind.shown,
      run: () => void setShown(kind.shown),
    }));
  const failed = createMemo(() => chosenJobs().filter((job) => job.state === "attention"));
  const waiting = createMemo(() => chosenJobs().filter((job) => job.state !== "running" && job.state !== "done"));
  const again = createMemo(() => chosenIds().map(songById).filter((song) => canRegenerate(song)) as SongRow[]);
  const actions = () => {
    const chosen = chosenIds();
    const only = chosen.length === 1 ? songAt(selectedRow()) : undefined;
    return [
      { id: "edit", label: t("book.edit"), icon: "edit" as const, primary: true, disabled: !only, run: () => void edit(only) },
      { id: "again", label: t("creator.again_n", again().length), disabled: !again().length, run: () => void openAdd(again().map((song) => ({ kind: "song" as const, song }))) },
      { id: "fix", label: t("creator.fix_n", failed().length), disabled: !failed().length, run: () => setFixing(failed().map((job) => job.item.id)) },
      ...(waiting().length ? [{ id: "remove", label: t("creator.remove"), run: () => void remove(waiting().map((job) => job.item.id)) }] : []),
      { id: "details", label: t("library.details"), disabled: !only?.sourceId, run: () => void openDetails(only!.id) },
    ];
  };
  return (
    <EditTable
      page={page}
      host={host}
      light={workshopTheme() === "light"}
      title={t("creator.table")}
      back={{ label: t("tv.row_workshop"), run: () => browse(false) }}
      kinds={kinds()}
      status={{ label: t("column.status"), cell: (song) => <StatusCell song={song as SongRow} /> }}
      open={(song) => void edit(song as SongRow)}
      isChosen={isSelected}
      choose={selectMore}
      menu={(song, x, y) => void setMenu({ song: song as SongRow, x, y })}
      chosen={t("creator.chosen", chosenIds().length)}
      actions={actions()}
      foot={<TextsProgress />}
    />
  );
}
