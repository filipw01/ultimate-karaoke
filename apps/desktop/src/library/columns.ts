import type { Column } from "../bindings";

/** Where a song is in the engine's hands: only in Creator mode, not chosen or sorted by. */
export type ShownColumn = Column | "Status";

type ColumnLook = {
  /** A track of the grid. */
  width: string;
  /** The least room it needs, in px: the table scrolls sideways when the window has less. */
  min: number;
  /** Media has nothing to sort by. */
  sorts: boolean;
};

/** In the table's order. The sizes are Ultrastar DJ's. */
export const COLUMNS: Record<ShownColumn, ColumnLook> = {
  Title: { width: "minmax(180px, 3fr)", min: 180, sorts: true },
  Status: { width: "224px", min: 224, sorts: false },
  Artist: { width: "minmax(140px, 2fr)", min: 140, sorts: true },
  Year: { width: "60px", min: 60, sorts: true },
  Language: { width: "170px", min: 170, sorts: true },
  Genre: { width: "180px", min: 180, sorts: true },
  Tags: { width: "160px", min: 160, sorts: true },
  Edition: { width: "160px", min: 160, sorts: true },
  Creator: { width: "130px", min: 130, sorts: true },
  Bpm: { width: "60px", min: 60, sorts: true },
  Rating: { width: "70px", min: 70, sorts: true },
  Source: { width: "90px", min: 90, sorts: true },
  Media: { width: "60px", min: 60, sorts: false },
  Plays: { width: "70px", min: 70, sorts: true },
  Ratings: { width: "90px", min: 90, sorts: true },
  Liked: { width: "70px", min: 70, sorts: true },
  Accuracy: { width: "100px", min: 100, sorts: true },
};

const ORDER = Object.keys(COLUMNS) as ShownColumn[];
export type OptionalColumn = Exclude<ShownColumn, "Title" | "Status">;
export const OPTIONAL_COLUMNS = ORDER.filter((c): c is OptionalColumn => c !== "Title" && c !== "Status");

export const ACTIONS_WIDTH = 36;
/** Left and right of a row. */
export const ROW_PADDING = 32;

/** The columns to show: the title always, the chosen ones in the table's order. */
export const shownColumns = (chosen: readonly Column[], withStatus = false) =>
  ORDER.filter((c) => c === "Title" || (c === "Status" ? withStatus : chosen.includes(c)));

export const gridTemplate = (columns: readonly ShownColumn[]) =>
  [...columns.map((c) => COLUMNS[c].width), `${ACTIONS_WIDTH}px`].join(" ");

export const leastWidth = (columns: readonly ShownColumn[]) =>
  columns.reduce((sum, c) => sum + COLUMNS[c].min, ACTIONS_WIDTH + ROW_PADDING);

export const toggled = (chosen: readonly Column[], column: Column) =>
  chosen.includes(column) ? chosen.filter((c) => c !== column) : [...chosen, column];

/** A click on a header: another column upwards, or the most played first; the same one turned round. */
export const sortedBy = (now: { sortBy: Column; descending: boolean }, column: Column) => ({
  sortBy: column,
  descending: now.sortBy === column ? !now.descending : column === "Plays",
});
