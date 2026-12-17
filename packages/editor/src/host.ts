/** What the editor needs from the app around it. */

export interface EditorHost {
  /** The user leaves the editor. Everything is saved by then. */
  close(): void;

  /** Opens the song before or after this one in the library's current filter: another `session` for the component. Everything is
   * saved by then. `neighbours` says which there are; left out: the editor has no buttons for it. */
  openSong?(direction: 'previous' | 'next'): void;
  neighbours?(): { readonly previous: boolean; readonly next: boolean };

  /** The system's window to choose a file: its path, null if the user closed it. */
  pickFile(kind: 'image' | 'video' | 'audio'): Promise<string | null>;

  readonly settings: SettingsStore;
}

/** Small texts kept by the app, not by the engine: the toolbar's layout, and for each song the flags, the notes and the view. */
export interface SettingsStore {
  read(key: string): Promise<string | null>;
  write(key: string, value: string): Promise<void>;
}

/** The keys in use. `session` is the engine's id of the song. */
export const settingKeys = {
  hiddenTools: 'editor.tools.hidden',
  flags: (session: string) => `editor.song.${session}.flags`,
  notes: (session: string) => `editor.song.${session}.notes`,
  view: (session: string) => `editor.song.${session}.view`,
} as const;
