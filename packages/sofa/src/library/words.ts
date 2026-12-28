/** The words of a song's file as somebody reads them, and which singers can take which voice. */
import type { Named, Who } from './place-host.ts';

/** One line of the file's text is one syllable; `- 12` ends a line of the song, `P1` and `P2` begin a duet's voices. */
export function lyricsOf(chart: string): string[][] {
  const voices: string[][] = [];
  let lines: string[] = [];
  let line = '';
  const endLine = () => {
    if (line.trim()) lines.push(line.replaceAll(/\s+/g, ' ').trim());
    line = '';
  };
  const endVoice = () => {
    endLine();
    if (lines.length) voices.push(lines);
    lines = [];
  };
  for (const raw of chart.split(/\r?\n/)) {
    const note = /^[:*FRG]\s*-?\d+\s+-?\d+\s+-?\d+ ?(.*)$/.exec(raw);
    if (note) line += note[1]!.replaceAll('~', '');
    else if (/^-/.test(raw)) endLine();
    else if (/^P\s*[1-9]/.test(raw)) endVoice();
    else if (/^E\s*$/.test(raw)) break;
  }
  endVoice();
  return voices;
}

export const isSame = (a: Who, b: Who) => ('name' in a ? 'name' in b && a.name === b.name : 'voice' in b && a.voice === b.voice);

/** So many can sing where the host does not say how many microphones there are. */
export const MOST = 4;

/** Presses a name; at most `most` are chosen. `voice`: in a duet, the voice whose row it stands in; somebody is in one of them, or alone in both. */
export function withSinger(chosen: readonly Named[], who: Who, voice?: 0 | 1, most = MOST): Named[] {
  const there = chosen.find(one => isSame(one.who, who));
  const others = chosen.filter(one => one !== there);
  if (there && (voice === undefined || there.voice === voice || !others.length)) return others;
  if (others.length >= most) return [...chosen];
  return [...others, voice === undefined ? { who } : { who, voice }];
}

/** Alone in a duet, one name sings both voices. */
export const singsVoice = (chosen: readonly Named[], who: Who, voice?: 0 | 1): boolean =>
  chosen.some(one => isSame(one.who, who) && (voice === undefined || one.voice === voice || chosen.length === 1));

export const swappedVoices = (chosen: readonly Named[]): Named[] => chosen.map(one => ({ ...one, voice: one.voice ? 0 : 1 }));
