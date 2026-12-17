import { For, Repeat, Show, createEffect, createMemo, createSignal, onSettled } from "solid-js";
import { mode, settings, tip } from "../app-state";
import type { SongRow } from "../bindings";
import { edit } from "../creator/state";
import { StatusCell } from "../creator/status";
import { failures } from "../party/state";
import { loadPreview } from "../sound/player";
import { type TextKey, t } from "../texts";
import { Icon } from "../ui/icon";
import { COLUMNS, type ShownColumn, gridTemplate, leastWidth, shownColumns, sortedBy } from "./columns";
import { changeQuery, isAvailable, isSelected, marks, numbers, query, rowCount, select, selectMore, selectedId, selectedRow, setMenu, songAt, sourceLabel } from "./state";
import { ROW_HEIGHT, firstRow, rowOfSlot, scrollToShow, slotCount } from "./window";

const HEAD_HEIGHT = 36;

export const COLUMN_LABELS: Record<ShownColumn, TextKey> = {
  Status: "column.status",
  Title: "column.title",
  Artist: "column.artist",
  Year: "column.year",
  Language: "column.language",
  Genre: "column.genre",
  Tags: "column.tags",
  Edition: "column.edition",
  Creator: "column.creator",
  Bpm: "column.bpm",
  Rating: "column.rating",
  Source: "column.source",
  Media: "library.media",
  Plays: "column.plays",
  Ratings: "column.ratings",
  Liked: "column.liked",
  Accuracy: "column.accuracy",
};

const COLUMN_TIPS: Partial<Record<ShownColumn, TextKey>> = {
  Plays: "library.plays_tip",
  Ratings: "library.ratings_tip",
  Liked: "library.liked_tip",
  Accuracy: "library.accuracy_tip",
};

/** The song table. A fixed set of row elements shows the rows of the window: nothing is created while scrolling. */
export function SongTable() {
  const [top, setTop] = createSignal(0);
  const [height, setHeight] = createSignal(900);
  const columns = createMemo(() => shownColumns(settings().columns, mode() === "creator"));
  const count = createMemo(rowCount);
  const first = createMemo(() => firstRow(top()));
  const slots = createMemo(() => slotCount(height()));
  let scroller!: HTMLDivElement;

  onSettled(() => {
    const measure = () => setHeight(scroller.clientHeight);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(scroller);
    return () => observer.disconnect();
  });

  // Another search or order begins at its top; the same one, asked again after a change, stays where it is
  // (the songs the engine works on come and go by themselves: that is no other search)
  const asked = createMemo(() => JSON.stringify({ ...query(), creator: typeof query().creator }));
  createEffect(asked, () => void scroller.scrollTo({ top: 0 }), { defer: true });
  // The chosen song stays in view when the keyboard moves the choice
  createEffect(selectedId, () => {
    const row = selectedRow();
    const to = row < 0 ? undefined : scrollToShow(row, scroller.scrollTop, scroller.clientHeight, HEAD_HEIGHT);
    if (to !== undefined) scroller.scrollTo({ top: to });
  });

  const grid = () => ({ "grid-template-columns": gridTemplate(columns()) });
  return (
    <div
      class="table"
      role="grid"
      aria-rowcount={count()}
      ref={(el) => (scroller = el)}
      onScroll={(event) => setTop(event.currentTarget.scrollTop)}
    >
      <div style={{ "min-width": `${leastWidth(columns())}px` }}>
        <div class="table-head" role="row" style={grid()}>
          <For each={columns()}>
            {(column) => (
              <Show when={COLUMNS[column].sorts} fallback={<span class="label ellipsis">{t(COLUMN_LABELS[column])}</span>}>
                <button type="button" class="label ellipsis" title={tip(COLUMN_TIPS[column] && t(COLUMN_TIPS[column]))} onClick={() => column !== "Status" && void changeQuery(sortedBy(query(), column))}>
                  {t(COLUMN_LABELS[column])}
                  {query().sortBy === column ? (query().descending ? " ▼" : " ▲") : ""}
                </button>
              </Show>
            )}
          </For>
        </div>
        <div class="rows" style={{ height: `${count() * ROW_HEIGHT}px` }}>
          <Repeat count={slots()}>
            {(slot) => {
              const row = createMemo(() => rowOfSlot(slot, first(), slots()));
              const song = createMemo(() => songAt(row()));
              return (
                <div
                  role="row"
                  class={["song-row", { alt: row() % 2 === 1, selected: !!song() && isSelected(song()!.id), unavailable: !!song() && !isAvailable(song()!) }]}
                  style={{ ...grid(), transform: `translateY(${row() * ROW_HEIGHT}px)`, display: song() ? "" : "none" }}
                  title={tip(song() && !isAvailable(song()!) ? t(song()!.sourceId === "usdb" ? "library.usdb_offline" : "library.source_unreachable") : undefined)}
                  onPointerDown={(event) => choose(song(), event)}
                  onDblClick={() => (mode() === "creator" ? void edit(song()) : void (song() && loadPreview(song()!.id)))}
                  onContextMenu={(event) => {
                    event.preventDefault();
                    openMenu(song(), event.clientX, event.clientY);
                  }}
                >
                  <For each={columns()}>{(column) => <Cell column={column} song={song()} />}</For>
                  <button
                    type="button"
                    class="icon-button more"
                    tabindex="-1"
                    aria-label={t("library.actions")}
                    onClick={(event) => openMenu(song(), event.clientX, event.clientY)}
                  >
                    <Icon name="more" class="md" />
                  </button>
                </div>
              );
            }}
          </Repeat>
        </div>
      </div>
    </div>
  );
}

function choose(song: SongRow | undefined, event: PointerEvent) {
  const more = mode() === "creator" && song && event.button === 0 && (event.ctrlKey || event.metaKey || event.shiftKey);
  if (more) return selectMore(song.id, event.shiftKey);
  // The menu of several chosen songs is for all of them
  if (event.button !== 0 && song && isSelected(song.id)) return;
  select(song?.id);
}

const openMenu = (song: SongRow | undefined, x: number, y: number) => song && setMenu({ song, x, y });

/** One cell: its column never changes, its song does. */
function Cell(props: { column: ShownColumn; song: SongRow | undefined }) {
  switch (props.column) {
    case "Title":
      return <TitleCell song={props.song} />;
    case "Status":
      return <StatusCell song={props.song} />;
    case "Rating":
      return <span class="cell">{"★".repeat(props.song?.stars ?? 0)}</span>;
    case "Bpm":
      return <span class="cell">{props.song?.bpm ? Math.round(props.song.bpm) : ""}</span>;
    case "Source":
      return (
        <span class="cell">
          <Show when={props.song?.sourceId}>
            <span class={["chip ellipsis", { usdb: props.song?.sourceId === "usdb" }]}>{props.song ? sourceLabel(props.song) : ""}</span>
          </Show>
        </span>
      );
    case "Media":
      return (
        <span class="cell icons">
          <Show when={props.song?.hasAudio}>
            <Icon name="note" class="sm" tip={tip(t("library.local_audio"))} />
          </Show>
          <Show when={props.song?.hasVideo}>
            <Icon name="movie" class="sm" tip={tip(t("library.local_video"))} />
          </Show>
          <Show when={props.song?.hasYoutube}>
            <Icon name="youtube" class="sm" tip={tip("YouTube")} />
          </Show>
        </span>
      );
    case "Plays":
      return <span class="cell muted">{props.song && numbers().plays[props.song.id]}</span>;
    case "Ratings":
      return <span class="cell muted">{props.song && numbers().ratings[props.song.id]?.count}</span>;
    case "Liked":
      return <span class="cell muted">{props.song && numbers().ratings[props.song.id]?.liked?.toFixed(1)}</span>;
    case "Accuracy":
      return <span class="cell muted">{props.song && numbers().ratings[props.song.id]?.accuracy?.toFixed(1)}</span>;
    case "Artist":
      return <span class="cell">{props.song?.artist}</span>;
    case "Year":
      return <span class="cell">{props.song?.year}</span>;
    case "Language":
      return <span class="cell">{props.song?.language}</span>;
    case "Genre":
      return <span class="cell">{props.song?.genre}</span>;
    case "Tags":
      return <span class="cell">{props.song?.tags}</span>;
    case "Edition":
      return <span class="cell">{props.song?.edition}</span>;
    case "Creator":
      return <span class="cell">{props.song?.creator}</span>;
  }
}

function TitleCell(props: { song: SongRow | undefined }) {
  const mark = createMemo(() => (props.song ? marks().get(props.song.id) : undefined));
  const brokenTip = () => (mark()?.note ? t("library.marked_broken_note", mark()!.note) : t("library.marked_broken"));
  const failure = createMemo(() => (props.song ? failures().get(props.song.id) : undefined));
  return (
    <span class="cell main-cell">
      <Show when={failure()}>
        {(failure) => <Icon name="warning" class="md bad" tip={tip(t("library.load_failed_tip", failure().atMs, failure().reason))} />}
      </Show>
      <Show when={mark()?.blacklisted}>
        <Icon name="block" class="md bad" tip={tip(t("library.blacklisted_tip"))} />
      </Show>
      <Show when={mark()?.broken}>
        <Icon name="report" class="md bad" tip={tip(brokenTip())} />
      </Show>
      <Show when={mark()?.favourite}>
        <Icon name="favourite" class="md favourite" tip={tip(t("library.favourite"))} />
      </Show>
      <Show when={props.song?.isDuet}>
        <Icon name="group" class="md duet" tip={tip(t("library.duet_two_voices"))} />
      </Show>
      <Show when={props.song?.isDraft}>
        <Icon name="editNote" class="md draft" tip={tip(t("library.draft_tip"))} />
      </Show>
      <span class="ellipsis">{props.song?.title}</span>
    </span>
  );
}
