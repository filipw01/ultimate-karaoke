/** The calls of the Python engine the editor makes: those of packages/engine-client, so tests can stand in for them. */
import type { EngineClient } from '@uk/engine-client';

/** Their names, for an app that puts something of its own around every call. `getAudioUrl`, `getCoverUrl` and `getBgImageUrl` answer
 * at once, the others with a promise. */
export const EDITOR_CALLS = [
  'getEditorData', 'saveEditorState', 'updateMetadata', 'setSongTags', 'getAudioUrl',
  'editVocal', 'restoreSegment',
  'previewSegment', 'previewRecording', 'hyphenateLyrics', 'generateSegment', 'suggestVibrato',
  'listBackups', 'createBackup', 'restoreBackup', 'deleteBackup',
  'findUsdbCharts', 'useUsdbChart', 'saveMicTrail',
  'getSongOutput', 'syncSongOutput', 'searchYouTube',
  'getAssetsMeta', 'uploadCover', 'deleteCover', 'getCoverUrl', 'uploadBgImage', 'deleteBgImage', 'getBgImageUrl',
] as const satisfies readonly (keyof EngineClient)[];

export type EditorEngine = Pick<EngineClient, (typeof EDITOR_CALLS)[number]>;
