/** What the Songbook panel says and how large its code is. */
import type { PublicLink, SongbookStatus } from './songbook-host.ts';
import type { Translate } from './texts.ts';

/** How far the public link is, while there is no address to show. */
export function linkText(t: Translate, link: PublicLink): string {
  switch (link.state) {
    case 'connecting': return t('songbook.connecting');
    case 'reconnecting': return t('songbook.reconnecting');
    case 'failed': return link.reason;
    case 'off': case 'open': return '';
  }
}

/** The DJ's choice, but they should know what it means. */
export const isOpenToAll = ({ isPublic, pinEnabled }: SongbookStatus): boolean => isPublic && !pinEnabled;

/** Below are the system's. null: no port. */
export function portOf(text: string): number | null {
  const port = /^\s*\d+\s*$/.test(text) ? Number(text) : NaN;
  return port >= 1024 && port <= 65535 ? port : null;
}

/** The side of one square of the code in CSS pixels. It is a whole number of the screen's: with blurred edges phones cannot read it. */
export const squareSize = (count: number, room: number, pixelRatio: number): number => Math.max(1, Math.floor((room * pixelRatio) / count)) / pixelRatio;
