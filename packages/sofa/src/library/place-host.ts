/** What the place "Songs" needs of the app, beside what the table of the Workshop needs (host.ts). */
import type { JSX } from '@solidjs/web';
import type { MicMark } from '../settings-host.ts';
import type { Entry, SongRow, SongsHost } from './host.ts';

/** One of tonight's names, or the unnamed voice of a microphone. */
export type Who = { name: string } | { voice: number };
export interface Person { readonly who: Who; readonly name: string; /** Colour and mark of the microphone they hold. */ readonly color?: string | undefined; readonly mark?: MicMark | undefined }
/** `voice`: 0 or 1 in a duet. */
export interface Named { readonly who: Who; readonly voice?: number | null }

/** The song that is listened to, on the TV's own speakers. */
export interface Listening {
  readonly id: string;
  readonly isLoading: boolean;
  readonly isPlaying: boolean;
  /** 0 while it is not known. */
  readonly lengthSec: number;
  /** Where it is at this moment. */
  readonly positionSec: () => number;
}

export interface PlaceHost extends Pick<SongsHost,
  'query' | 'changeQuery' | 'sources' | 'result' | 'scanning' | 'rowCount' | 'songAt' | 'selectedRow' | 'select' | 'markOf' | 'changeMark'
  | 'numbers' | 'failures' | 'songDetails' | 'pictureOf' | 'showSongInFolder' | 'openSongOnUsdb' | 'openSongOnYoutube' | 'edit' | 'addFolder'
  | 'party' | 'activePlayers' | 'playerName' | 'setNewSongsFor' | 'moveInQueue' | 'removeFromQueue' | 'clearQueue' | 'acceptRequest' | 'dismissRequest'> {
  /** So many can sing one song at most: as many as there are microphones, 4 to 8. None: 4. */
  mostSingers?(): number;
  songById(id: string): SongRow | undefined;
  /** Any song that can be sung now and is not marked; not this one again. */
  anySong(not?: string): string | undefined;
  /** The Workshop, to make a song that is not there: its search has the typed words, but does not start by itself. */
  make(search: string): unknown;
  /** Tonight's names, and the voices of microphones nobody has named. */
  people(): readonly Person[];
  /** A name without a phone. The name as it is kept. */
  addPerson(name: string): Promise<string>;
  /** Empty: whoever holds a microphone. */
  singersOf(entry: Entry): readonly Named[];
  setSingers(entry: Entry, singers: readonly Named[]): Promise<unknown>;
  /** At the end of tonight's songs. Empty: as "New songs are sung by" says. */
  addSong(songId: string, singers: readonly Named[]): Promise<unknown>;
  /** To the stage, before everything that waits. */
  singNow(songId: string, singers: readonly Named[]): Promise<unknown>;
  listening(): Listening | undefined;
  /** Plays a song from there. */
  listen(songId: string, fromSec: number): Promise<unknown>;
  pauseOrPlay(): unknown;
  seek(sec: number): unknown;
  stopListening(): unknown;
  /** Earlier versions of the song's file. */
  versions?: (song: SongRow, restored: () => void) => JSX.Element;
}
