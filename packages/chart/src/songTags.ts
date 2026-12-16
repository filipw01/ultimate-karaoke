/** A song's tags and draft status: the chart's #TAGS header, "Draft, Christmas, Party"
 * (creator/docs/features/song-tags.md). `Draft` is the status (a generated chart the user hasn't marked done), the other
 * entries are the user's tags. The backend writes the header (POST /api/song-tags); these pure functions read it and
 * build the tag editor's lists. Twin of creator/backend/services/song_tags.py. */

export const DRAFT = 'Draft';

export interface SongStatus {
  tags: string[];
  draft: boolean;
}

/** The UltraStar format's examples of common tags (usdx.eu/format, #TAGS): suggestions until the user has their own. */
export const COMMON_TAGS: readonly string[] = ['Party', 'Feel-Good', 'Charts', 'Cover Songs', 'Summer', 'Love Songs',
  'Guilty Pleasure', 'Disney', 'Christmas', 'Halloween', 'Club', 'Dancefloor', 'Underground', 'Mainstream', 'Slow'];

// Control and invisible characters: a line break would end the header
const INVISIBLE = /[\u0000-\u001f\u007f-\u009f​⁠﻿]/g;

const key = (tag: string) => tag.toLowerCase();

type Text = string | null | undefined;

export function isDraftTag(tag: Text): boolean {
  return key((tag ?? '').trim()) === 'draft';
}

/** "Christmas, party ,, christmas" → ["Christmas", "party"]: entries trimmed, inner spaces single, empty and repeated
 * entries (ignoring case) left out; the first spelling stays. A list is read as its entries. */
export function splitTags(value: Text | readonly Text[]): string[] {
  const values: readonly Text[] = typeof value === 'string' || value == null ? [value] : value;
  const tags: string[] = [];
  const seen = new Set<string>();
  for (const part of values.flatMap(v => (v ?? '').split(','))) {
    const tag = part.replace(INVISIBLE, '').split(/\s+/).filter(Boolean).join(' ');
    if (tag && !seen.has(key(tag))) {
      seen.add(key(tag));
      tags.push(tag);
    }
  }
  return tags;
}

/** {tags, draft} from a #TAGS value (or a list of its entries). */
export function songStatus(value: Text | readonly Text[]): SongStatus {
  const entries = splitTags(value);
  return { tags: entries.filter(tag => !isDraftTag(tag)), draft: entries.some(isDraftTag) };
}

/** The #TAGS value: `Draft` first for a draft, then the tags; '' when there is nothing. */
export function tagsHeader(tags: readonly string[] | null | undefined, draft: boolean): string {
  return [...(draft ? [DRAFT] : []), ...splitTags(tags || []).filter(tag => !isDraftTag(tag))].join(', ');
}

/** `tags` with the comma-separated tags typed in `input` added. A repeat isn't added twice, and `Draft` is the song's
 * status, not a tag (draftTyped tells the editor to say so). */
export function addTags(tags: readonly string[] | null | undefined, input: string): { tags: string[]; draftTyped: boolean } {
  const typed = splitTags(input);
  return {
    tags: splitTags([...(tags || []), ...typed]).filter(tag => !isDraftTag(tag)),
    draftTyped: typed.some(isDraftTag),
  };
}

export function removeTag(tags: readonly string[] | null | undefined, tag: string): string[] {
  return (tags || []).filter(t => key(t) !== key(tag));
}

/** Every tag of `lists` (one list per song) once, the first spelling, without `Draft`, sorted ignoring case: the tags the
 * user already gave their projects and library songs. */
export function knownTags(lists: readonly (readonly string[])[] | null | undefined): string[] {
  return splitTags((lists || []).flat()).filter(tag => !isDraftTag(tag))
    .sort((a, b) => a.localeCompare(b, undefined, { sensitivity: 'base' }));
}

/** What the tag editor offers: the user's own tags, then the common ones, without those the song has; only those
 * containing `typed` while something is typed. */
export function tagSuggestions(
  known: readonly string[] | null | undefined, current: readonly string[] | null | undefined, typed = '', limit = 12,
): string[] {
  const have = new Set((current || []).map(key));
  const wanted = key(typed.trim());
  return splitTags([...(known || []), ...COMMON_TAGS])
    .filter(tag => !have.has(key(tag)) && !isDraftTag(tag) && (!wanted || key(tag).includes(wanted)))
    .slice(0, limit);
}

/** The song library's tag filter: '' (all songs), 'draft' (drafts only) or 'tag:<tag>'. */
export type TagFilter = '' | 'draft' | `tag:${string}`;

/** Whether a library row passes the tag filter. */
export function matchesTagFilter(song: Partial<SongStatus>, filter: TagFilter): boolean {
  if (filter === 'draft') return !!song.draft;
  if (filter.startsWith('tag:')) return (song.tags || []).some(tag => key(tag) === key(filter.slice(4)));
  return true;
}

/** A library row's text for the search box: its values, its tags, and "Draft" for a draft. */
export function searchText(song: Partial<SongStatus>): string {
  const values = Object.entries(song).filter(([name, value]) => name !== 'draft' && typeof value === 'string')
    .map(([, value]) => value);
  return [...values, ...(song.tags || []), song.draft ? DRAFT : ''].join(' ').toLowerCase();
}
