/** What deleting takes away, found out before the user is asked. */
import type { StorageInfo } from '@uk/engine-client';
import { folderOf } from './format.ts';
import type { Ask } from './host.ts';

export type StoredProject = StorageInfo['sessions'][number];
export type StoredModel = StorageInfo['models'][number];

/** What stays of a song when its project goes. The engine never deletes a song's folder. */
export type Stays =
  /** In this folder. `isOld`: the last changes could not be written there, they are only in the project. */
  | { readonly kind: 'saved'; readonly folder: string; readonly isOld: boolean }
  /** It was opened from the library: its folder is there as it was saved last. */
  | { readonly kind: 'library' }
  /** Nothing: the chart was never saved anywhere else. */
  | { readonly kind: 'onlyHere' }
  /** It has no chart yet. */
  | { readonly kind: 'noChart' };

export async function staysOf(ask: Ask, project: StoredProject): Promise<Stays> {
  const output = await ask(engine => engine.getSongOutput(project.id));
  // `path` is the chart in the song's folder
  if (output.path) return { kind: 'saved', folder: folderOf(output.path), isOld: output.saving || output.error !== null };
  if ((await ask(engine => engine.getAssetsMeta(project.id))).library_song) return { kind: 'library' };
  return { kind: project.status === 'generated' ? 'onlyHere' : 'noChart' };
}

export type Purpose = 'separate' | 'separate2' | 'hear' | 'align' | 'notes' | 'youtube' | 'rebuilt' | 'spare';

/** What a model is for, by the engine's English name of it. null: one this list doesn't know. */
export function purposeOf(model: StoredModel): Purpose | null {
  if (model.name.startsWith('YouTube tool cache')) return 'rebuilt';
  if (model.in_use === false) return 'spare';
  const known: readonly (readonly [RegExp, Purpose])[] = [
    [/roformer/i, 'separate2'], [/demucs/i, 'separate'], [/^Lyrics aligner|^Pitch model/, 'align'], [/whisper|^Alignment model/i, 'hear'], [/^Note model/, 'notes'], [/yt-dlp/i, 'youtube'],
  ];
  return known.find(([name]) => name.test(model.name))?.[1] ?? null;
}

/** It lies in a folder other programs use too. */
export const isShared = (model: StoredModel, dataDir: string): boolean => !model.path.startsWith(dataDir);
