import type { FilterChoices, LibraryQuery, RatingFilter, SongSource } from "../bindings";
import type { TextKey } from "../texts";

/** A line of a drop-down. `value` "" is the first one: no filter. */
export type Option = {
  value: string;
  label: string;
  count?: number | undefined;
  /** 1 is normal. */
  opacity?: number | undefined;
};

const EMPTY = 0.4;
const NOT_CONNECTED = 0.45;
const LOCAL = "local";

type Translate = (key: TextKey, ...args: (string | number)[]) => string;

const RATING_LABELS: Record<RatingFilter, TextKey | string> = {
  Favourites: "library.filter_favourites",
  Duets: "library.filter_duets",
  Broken: "library.filter_broken",
  Blacklisted: "library.filter_blacklisted",
  Stars1: "★",
  Stars2: "★★",
  Stars3: "★★★",
  Stars4: "★★★★",
};

const faded = (count: number) => (count === 0 ? EMPTY : undefined);

export function ratingOptions(filters: FilterChoices, t: Translate): Option[] {
  return [
    { value: "", label: t("library.filter_rating"), count: filters.ratingTotal },
    ...filters.ratings.map(({ value, count }) => {
      const label = RATING_LABELS[value];
      return { value, count, label: label.startsWith("★") ? label : t(label as TextKey), opacity: faded(count) };
    }),
  ];
}

export function listOptions(label: string, total: number, choices: { value: string; count: number }[]): Option[] {
  return [{ value: "", label, count: total }, ...choices.map((c) => ({ ...c, label: c.value, opacity: faded(c.count) }))];
}

/** The drafts first: they are what the Creator still has to check. */
export function tagOptions(filters: FilterChoices, t: Translate): Option[] {
  const isDraft = (c: { value: string }) => c.value.toLowerCase() === "draft";
  const options = listOptions(t("library.filter_tags"), filters.tagTotal, filters.tags.filter((c) => !isDraft(c)));
  const draft = filters.tags.find(isDraft);
  if (draft) options.splice(1, 0, { ...draft, label: t("library.filter_drafts"), opacity: faded(draft.count) });
  return options;
}

export function sourceOptions(filters: FilterChoices, sources: readonly SongSource[], t: Translate): Option[] {
  const count = (id: string) => filters.sources.find((c) => c.value === id)?.count ?? 0;
  const on = sources.filter((s) => s.enabled);
  const folders = on.filter((s) => s.path !== null);
  const options: Option[] = [{ value: "", label: t("library.filter_all_sources"), count: filters.sourceTotal }];
  if (folders.length > 1) {
    const all = folders.reduce((sum, s) => sum + count(s.id), 0);
    options.push({ value: LOCAL, label: t("library.filter_local_folders"), count: all, opacity: faded(all) });
  }
  for (const s of on) {
    options.push({
      value: s.id,
      label: s.available ? s.label : t("library.source_not_connected", s.label),
      count: count(s.id),
      opacity: s.available ? faded(count(s.id)) : NOT_CONNECTED,
    });
  }
  return options;
}

export const sourceIdsOf = (choice: string, sources: readonly SongSource[]): string[] | null =>
  choice === "" ? null : choice === LOCAL ? sources.filter((s) => s.path !== null).map((s) => s.id) : [choice];

export const NO_FILTERS = { search: "", rating: null, language: null, genre: null, decade: null, tag: null, sourceIds: null } as const;

export const hasFilters = (q: LibraryQuery) =>
  q.search !== "" || q.rating !== null || q.language !== null || q.genre !== null || q.decade !== null || q.tag !== null || q.sourceIds !== null;
