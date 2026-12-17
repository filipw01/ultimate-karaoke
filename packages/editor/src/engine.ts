/** The calls of the Python engine the editor makes: those of packages/engine-client, so tests can stand in for them. */
import type { EngineClient } from '@uk/engine-client';
import type { Downloads } from './downloads.ts';

/** Their names, for an app that puts something of its own around every call. `getAudioUrl`, `getCoverUrl` and `getBgImageUrl` answer
 * at once, and so does `streamDownload`, with the function that stops it; the others answer with a promise. */
export const EDITOR_CALLS = [
  'getEditorData', 'getProcessingQueue', 'streamDownload', 'saveEditorState', 'updateMetadata', 'setSongTags', 'getAudioUrl',
  'editVocal', 'restoreSegment',
  'previewSegment', 'previewRecording', 'hyphenateLyrics', 'generateSegment', 'suggestVibrato',
  'listBackups', 'createBackup', 'restoreBackup', 'deleteBackup',
  'findUsdbCharts', 'useUsdbChart', 'saveMicTrail',
  'getSongOutput', 'syncSongOutput', 'searchYouTube',
  'getAssetsMeta', 'uploadCover', 'deleteCover', 'getCoverUrl', 'uploadBgImage', 'deleteBgImage', 'getBgImageUrl',
] as const satisfies readonly (keyof EngineClient)[];

export type EditorEngine = Pick<EngineClient, (typeof EDITOR_CALLS)[number]>;

const AT_ONCE: ReadonlySet<keyof EditorEngine> = new Set(['getAudioUrl', 'getCoverUrl', 'getBgImageUrl', 'streamDownload']);

/** The same calls; one that needs a download first asks the user for it and is then made again. */
export function askingFirst(engine: EditorEngine, downloads: Downloads): EditorEngine {
  type Call = (...args: unknown[]) => unknown;
  const call = (name: keyof EditorEngine, args: unknown[]) => (engine[name] as Call)(...args);
  return Object.fromEntries(EDITOR_CALLS.map(name => [
    name, AT_ONCE.has(name) ? (...args: unknown[]) => call(name, args) : (...args: unknown[]) => downloads.withDownloads(async () => call(name, args)),
  ])) as EditorEngine;
}
