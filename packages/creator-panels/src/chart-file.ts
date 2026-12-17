/** A chart from anywhere, as far as it has to be known before the engine gets it. */
import { chartHeaders, isDuet, singerNames } from '@uk/chart';
import { youTubeId } from '@uk/editor/youtube';

export interface ChartFile {
  readonly file: File;
  readonly artist: string;
  readonly title: string;
  readonly duet: { readonly p1: string; readonly p2: string } | null;
  /** The id of the video it names (USDB: `#VIDEO:v=…,co=…`, or `#YOUTUBE`): its sound can be the full mix. */
  readonly video: string | null;
  /** It has notes and a tempo, so the engine can open it. */
  readonly isGood: boolean;
}

/** As the engine reads them: UTF-8, else the encoding of old Windows programs. */
export function decode(bytes: Uint8Array): string {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder('windows-1252').decode(bytes);
  }
}

export async function readChart(file: File): Promise<ChartFile> {
  const text = decode(new Uint8Array(await file.arrayBuffer()));
  const headers = chartHeaders(text);
  const video = (headers['VIDEO'] ?? '').split(',').find(part => part.startsWith('v='))?.slice(2) || headers['YOUTUBE'] || '';
  return {
    file,
    artist: headers['ARTIST'] ?? '',
    title: headers['TITLE'] ?? '',
    duet: isDuet(text) ? singerNames(headers) : null,
    video: youTubeId(video),
    isGood: Number.parseFloat((headers['BPM'] ?? '').replace(',', '.')) > 0 && /^\s*[:*FRG]\s*-?\d/m.test(text),
  };
}
