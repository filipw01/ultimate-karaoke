/** What the parts of a session that have a file of their own need of it. */
import type { EditorState } from '@uk/editor-model';
import type { EditorEngine } from './engine.ts';
import type { EditorHost } from './host.ts';
import type { SessionState } from './session.ts';
import type { Message, TextKey } from './texts.ts';

export interface Desk {
  readonly id: string;
  readonly engine: EditorEngine;
  readonly host: Pick<EditorHost, 'settings' | 'knownTags'>;
  state(): SessionState;
  set(changes: Partial<SessionState>): void;
  tell(key: TextKey, ...args: NonNullable<Message['args']>): void;
  change(edit: (editor: EditorState) => EditorState, options?: { show?: boolean }): void;
  save(): Promise<boolean>;
  reload(): Promise<boolean>;
  setStatus(changes: { tags: readonly string[] }): Promise<boolean>;
  closed(): boolean;
}

export const errorText = (error: unknown): string =>
  (error && typeof error === 'object' && 'detail' in error ? String(error.detail) : error instanceof Error ? error.message : String(error));
