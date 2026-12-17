/** The calls of the Python engine the editor makes: those of packages/engine-client, so tests can stand in for them. */
import type { EngineClient } from '@uk/engine-client';

export type EditorEngine = Pick<EngineClient, 'getEditorData' | 'saveEditorState' | 'updateMetadata' | 'setSongTags' | 'getAudioUrl'>;
