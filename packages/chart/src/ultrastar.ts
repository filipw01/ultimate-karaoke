import { isBreak } from './types.ts';
import type { ChartElement, ChartHeaders, ElementBody, Singer, SingerNames, SungBy } from './types.ts';

/**
 * Parse an Ultrastar .txt content string into the editor's list of notes and line breaks.
 *
 * In a duet (P1/P2 tracks) notes and breaks also have `singer`: 1, 2 or 'both' (in both tracks, read as one
 * element; an old chart's P3 too), sorted by beat. Twin of creator/backend/services/duet.py.
 */
export function parseUltrastar(content: string): ChartElement[] {
  const lines = content.replace(/\r\n/g, '\n').replace(/\r/g, '\n').split('\n');
  const parsed: ChartElement[] = [];
  let id = 0;
  let singer: SungBy | null = null; // the current track's singer in a duet

  for (const line of lines) {
    const trimmed = line.trimStart(); // trimStart only: a trailing space is part of the syllable
    const marker = trackMarker(trimmed);
    if (marker !== null) {
      singer = marker;
      continue;
    }
    const prefix = notePrefix(trimmed);
    if (prefix !== null) {
      // G is golden rap: a rap note with the golden bonus (isRap and isGolden)
      const isGolden = prefix === '*' || prefix === 'G';
      // R is the standard rap prefix; F: is accepted as legacy
      const isRap = prefix === 'G' || prefix === 'R' || prefix === 'R:' || prefix === 'F:';
      const isFreestyle = prefix === 'F';
      // Parse 3 numeric fields, then preserve the rest as syllable text
      // (including any leading space, which signals a word boundary in Ultrastar)
      const match = trimmed.substring(prefix.length).match(/^\s+(-?\d+)\s+(\d+)\s+(-?\d+) (.*)$/);

      if (match) {
        const startBeat = parseInt(match[1]!);
        const duration = parseInt(match[2]!);
        const pitch = parseInt(match[3]!);

        parsed.push({
          id: id++,
          startBeat,
          duration,
          pitch,
          syllable: match[4]!,
          isRap,
          isGolden,
          isFreestyle,
          confidence: 1.0,
          original: { startBeat, duration, pitch },
          ...(singer !== null ? { singer } : {}),
        });
      }
    } else if (trimmed.startsWith('-')) {
      const parts = trimmed.substring(1).trim().split(/\s+/);
      parsed.push({
        id: id++,
        type: 'break',
        startBeat: parseInt(parts[0] ?? '') || 0,
        endBeat: parseInt(parts[1] ?? '') || null,
        ...(singer !== null ? { singer } : {}),
      });
    }
  }

  return singer !== null ? mergeShared(parsed) : parsed;
}

/** The type at the start of a note line, or null for another line. */
function notePrefix(line: string): '*' | ':' | 'R' | 'R:' | 'G' | 'F' | 'F:' | null {
  if (line.startsWith('*')) return '*';
  if (line.startsWith(':')) return ':';
  if (line.startsWith('R ')) return 'R';
  if (line.startsWith('R:')) return 'R:';
  if (line.startsWith('G ')) return 'G';
  if (line.startsWith('F:')) return 'F:';
  if (line.startsWith('F ') || line === 'F') return 'F';
  return null;
}

// ──── Duets (creator/docs/plans/duets.md) ────

export const BOTH = 'both';

/** A note's text without what doesn't belong in it, as the backend's clean_syllable: odd spaces (non-breaking, tabs) as
 * plain ones, invisible and control characters removed, runs of spaces as one. A trailing space stays: it ends the word. */
export function cleanSyllable(text: string): string {
  return text
    .replace(/[\t  -   　]/g, ' ')
    .replace(/[\u0000-\u001f\u007f-\u009f​⁠﻿]/g, '')
    .replace(/ {2,}/g, ' ');
}

/** The singer a `P1`/`P2` line starts (1, 2), 'both' for an old chart's `P3`, else null. */
export function trackMarker(line: string): SungBy | null {
  const digit = line.trim().match(/^P\s*(\d)$/)?.[1];
  return digit === '1' ? 1 : digit === '2' ? 2 : digit === '3' ? BOTH : null;
}

/** The chart's headers as {KEY: value}, keys upper-case. */
export function chartHeaders(content: string): ChartHeaders {
  const headers: ChartHeaders = {};
  for (const line of content.split(/\r?\n|\r/)) {
    const m = line.match(/^#([\w]+):(.*)$/);
    if (m) headers[m[1]!.toUpperCase()] = m[2]!.trim();
  }
  return headers;
}

export function isDuet(content: string): boolean {
  return content.split(/\r?\n|\r/).some(line => trackMarker(line) !== null);
}

/** The singers' names from the headers ({KEY: value}, upper-case keys): #P1/#P2, else #DUETSINGERP1/P2, else
 * USDB's p1=/p2= in #VIDEO, else "Singer 1"/"Singer 2". */
export function singerNames(headers: ChartHeaders): SingerNames {
  const video: Record<string, string | undefined> = Object.fromEntries((headers['VIDEO'] || '').split(',')
    .filter(p => p.includes('=')).map(p => [p.slice(0, p.indexOf('=')), p.slice(p.indexOf('=') + 1)]));
  const name = (n: Singer) =>
    (headers[`P${n}`] || headers[`DUETSINGERP${n}`] || video[`p${n}`] || '').trim() || `Singer ${n}`;
  return { p1: name(1), p2: name(2) };
}

function elementKey(el: ElementBody): string {
  if (isBreak(el)) return `break|${el.startBeat}`;
  return [el.startBeat, el.duration, el.pitch, el.syllable, !!el.isGolden, !!el.isRap, !!el.isFreestyle].join('|');
}

const byBeat = (a: ElementBody, b: ElementBody) =>
  (a.startBeat - b.startBeat) || ((isBreak(a) ? 0 : 1) - (isBreak(b) ? 0 : 1));

/** Elements in both tracks (same beat, length, pitch, syllable, type) become one, sung by 'both'. Sorted by beat,
 * a break before the notes starting at its beat. Sets `singer` on the given elements. */
export function mergeShared<T extends ElementBody>(elements: readonly T[]): T[] {
  const first = new Map<string, T>();
  for (const el of elements) if (el.singer === 1 && !first.has(elementKey(el))) first.set(elementKey(el), el);
  const used = new Set<T>();
  const out: T[] = [];
  for (const el of elements) {
    if (el.singer === 2) {
      const twin = first.get(elementKey(el));
      if (twin && !used.has(twin)) {
        used.add(twin);
        twin.singer = BOTH;
        continue;
      }
    }
    out.push(el);
  }
  return out.sort(byBeat);
}

/** One singer's notes and breaks, in order, without breaks that would leave an empty line. In a duet an element
 * without a singer (made by a tool that doesn't know about duets) counts as sung by both, so it isn't lost. */
export function track<T extends ElementBody>(elements: readonly T[], singer: Singer): T[] {
  const out: T[] = [];
  const lastIsBreak = () => out.at(-1)?.type === 'break';
  for (const el of elements.filter(e => e.singer === singer || e.singer === BOTH || e.singer == null).sort(byBeat)) {
    if (!isBreak(el) || (out.length && !lastIsBreak())) out.push(el);
  }
  while (lastIsBreak()) out.pop();
  return out;
}

/** #P1/#P2 (format 1.0) and #DUETSINGERP1/P2 (older games, YASS) with the singers' names. */
export function duetHeaderLines(names: SingerNames): string[] {
  return [`#P1:${names.p1}`, `#P2:${names.p2}`, `#DUETSINGERP1:${names.p1}`, `#DUETSINGERP2:${names.p2}`];
}

export const DUET_HEADERS: ReadonlySet<string> =
  new Set(['P1', 'P2', 'P3', 'DUETSINGERP1', 'DUETSINGERP2', 'DUETSINGERP3']);

/**
 * Serialize notes and breaks (as produced by parseUltrastar) into Ultrastar note lines (no headers, no trailing "E").
 * A duet (any element with a singer) gets a P1 and a P2 track.
 *
 * Supports both the `isGolden`/`isRap`/`isFreestyle` boolean style (from parseUltrastar) and
 * the `type` string style ('golden', 'rap', 'freestyle', 'break') used internally by the editor.
 */
export function notesToUltrastar(notes: readonly ElementBody[]): string {
  if (notes.some(n => n.singer != null)) {
    const singers: Singer[] = [1, 2];
    return singers.map(s => [`P${s}`, noteLines(track(notes, s))].filter(Boolean).join('\n')).join('\n');
  }
  return noteLines(notes);
}

function noteLines(notes: readonly ElementBody[]): string {
  return notes.map(note => {
    if (isBreak(note)) return `- ${note.startBeat}`;
    const isGolden = note.isGolden || note.type === 'golden';
    const isRap = note.isRap || note.type === 'rap';
    const isFreestyle = note.isFreestyle || note.type === 'freestyle';
    const prefix = isRap && isGolden ? 'G' : isRap ? 'R' : isFreestyle ? 'F' : isGolden ? '*' : ':';
    return `${prefix} ${note.startBeat} ${note.duration} ${note.pitch} ${note.syllable}`;
  }).join('\n');
}
