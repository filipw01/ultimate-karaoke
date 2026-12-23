import type { FilterChoices, LibraryQuery, RatingFilter, SongSource } from './host.ts';
import type { TextKey } from '../texts.ts';

/** A line of a drop-down. `value` '' is the first one: no filter. */
export type Option = {
  value: string;
  label: string;
  count?: number | undefined;
  /** 1 is normal. */
  opacity?: number | undefined;
};

const EMPTY = 0.4;
const NOT_CONNECTED = 0.45;
const LOCAL = 'local';

type Translate = (key: TextKey, ...args: (string | number)[]) => string;

const RATING_LABELS: Record<RatingFilter, TextKey | string> = {
  Favourites: 'library.filter_favourites',
  Duets: 'library.filter_duets',
  Broken: 'library.filter_broken',
  Blacklisted: 'library.filter_blacklisted',
  Stars1: '★',
  Stars2: '★★',
  Stars3: '★★★',
  Stars4: '★★★★',
};

const faded = (count: number) => (count === 0 ? EMPTY : undefined);

export function ratingOptions(filters: FilterChoices, t: Translate): Option[] {
  return [
    { value: '', label: t('library.filter_rating'), count: filters.ratingTotal },
    ...filters.ratings.map(({ value, count }) => {
      const label = RATING_LABELS[value];
      return { value, count, label: label.startsWith('★') ? label : t(label as TextKey), opacity: faded(count) };
    }),
  ];
}

export function listOptions(label: string, total: number, choices: { value: string; count: number }[]): Option[] {
  return [{ value: '', label, count: total }, ...choices.map((c) => ({ ...c, label: c.value, opacity: faded(c.count) }))];
}

/** "1980s"; in Polish those of the 20th century are "lata 80.". */
export const decadeLabel = (decade: number, t: Translate) =>
  decade > 1900 && decade < 2000 ? t('songs.decade_1900s', decade % 100) : t('songs.decade', String(decade));

export const decadeOptions = (filters: FilterChoices, t: Translate): Option[] =>
  filters.decades.map(({ value, count }) => ({ value: String(value), count, label: decadeLabel(value, t), opacity: faded(count) }));

/** The drafts first: they are what the Creator still has to check. */
export function tagOptions(filters: FilterChoices, t: Translate): Option[] {
  const isDraft = (c: { value: string }) => c.value.toLowerCase() === 'draft';
  const options = listOptions(t('library.filter_tags'), filters.tagTotal, filters.tags.filter((c) => !isDraft(c)));
  const draft = filters.tags.find(isDraft);
  if (draft) options.splice(1, 0, { ...draft, label: t('library.filter_drafts'), opacity: faded(draft.count) });
  return options;
}

export function sourceOptions(filters: FilterChoices, sources: readonly SongSource[], t: Translate): Option[] {
  const count = (id: string) => filters.sources.find((c) => c.value === id)?.count ?? 0;
  const on = sources.filter((s) => s.enabled);
  const folders = on.filter((s) => s.path != null);
  const options: Option[] = [{ value: '', label: t('library.filter_all_sources'), count: filters.sourceTotal }];
  if (folders.length > 1) {
    const all = folders.reduce((sum, s) => sum + count(s.id), 0);
    options.push({ value: LOCAL, label: t('library.filter_local_folders'), count: all, opacity: faded(all) });
  }
  for (const s of on) {
    options.push({
      value: s.id,
      label: s.available ? s.label : t('library.source_not_connected', s.label),
      count: count(s.id),
      opacity: s.available ? faded(count(s.id)) : NOT_CONNECTED,
    });
  }
  return options;
}

export const sourceIdsOf = (choice: string, sources: readonly SongSource[]): string[] | null =>
  choice === '' ? null : choice === LOCAL ? sources.filter((s) => s.path != null).map((s) => s.id) : [choice];

export const NO_FILTERS = { search: '', rating: null, language: null, genre: null, decade: null, tag: null, sourceIds: null } as const;

export const hasFilters = (q: LibraryQuery) =>
  q.search !== '' || q.rating != null || q.language != null || q.genre != null || q.decade != null || q.tag != null || q.sourceIds != null;

/** The filters that are on, each with what turns it off. The search is not one of them. */
export function filtersOn(q: LibraryQuery, sources: readonly SongSource[], t: Translate): { key: string; label: string; off: Partial<LibraryQuery> }[] {
  const rating = q.rating && RATING_LABELS[q.rating];
  const [source, ...more] = q.sourceIds ?? [];
  return [
    { key: 'rating', label: rating && (rating.startsWith('★') ? rating : t(rating as TextKey)), off: { rating: null } },
    { key: 'language', label: q.language, off: { language: null } },
    { key: 'genre', label: q.genre, off: { genre: null } },
    { key: 'decade', label: q.decade == null ? null : decadeLabel(q.decade, t), off: { decade: null } },
    { key: 'tag', label: q.tag?.toLowerCase() === 'draft' ? t('library.filter_drafts') : q.tag, off: { tag: null } },
    { key: 'source', label: more.length ? t('library.filter_local_folders') : source && (sources.find(s => s.id === source)?.label ?? source), off: { sourceIds: null } },
  ].flatMap(({ key, label, off }) => (label ? [{ key, label, off }] : []));
}
