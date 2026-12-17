/** What the Creator's windows need from the app around them. */
import type { EngineClient } from '@uk/engine-client';
import type { VideoPreviewHost } from '@uk/editor/host';

/** The calls they make, so tests can stand in for them. */
export const CREATOR_CALLS = [
  'importUltrastar', 'newSession', 'uploadAudio', 'uploadCorrectedVocals', 'deleteSession', 'updateMetadata', 'generateEmptyUltrastar',
  'saveEditorState', 'syncSongOutput', 'getSongOutput', 'getAssetsMeta', 'retryQueuedSong', 'downloadYouTubeAudio', 'searchYouTube',
  'streamExtractVocals', 'cancelExtractVocals', 'searchLyricsOnline', 'getUsdbAccount', 'setUsdbAccount',
  'getSongSettings', 'saveSongSettings', 'getStorageInfo', 'cleanupOrphans', 'cleanupDebugData', 'deleteModelCache',
] as const satisfies readonly (keyof EngineClient)[];

export type CreatorEngine = Pick<EngineClient, (typeof CREATOR_CALLS)[number]>;

/** Makes a call of the engine, which is started if need be. If something has to be downloaded for it, the user is asked, and the same call
 * is made again: each call is asked for on its own. Rejects with what went wrong. */
export type Ask = <T>(call: (engine: CreatorEngine) => Promise<T>) => Promise<T>;

export interface CreatorHost {
  readonly ask: Ask;

  /** What went wrong, for the user. null: they said no to something themselves, there is nothing to tell. */
  reason(error: unknown): string | null;

  /** The one the editor gets. Left out: results can't be played before they are chosen. */
  readonly videoPreview?: VideoPreviewHost;

  /** Opens an address in the browser. Left out: no button. */
  openLink?(url: string): void;

  /** Shows a folder in the system's file manager. Left out: no button. */
  openFolder?(path: string): void;
}
