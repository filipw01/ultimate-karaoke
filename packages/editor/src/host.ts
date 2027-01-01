/** What the editor needs from the app around it. */

export interface EditorHost {
  /** The user leaves the editor. Everything is saved by then. */
  close(): void;

  /** Opens the song before or after this one in the library's current filter: another `session` for the component. Everything is
   * saved by then and this song is closed, so something has to come: another song, or the library if that fails.
   * `neighbours` says which there are, and may read signals; left out: the editor has no buttons for it. */
  openSong?(direction: Direction): void;
  neighbours?(): { readonly [D in Direction]: boolean };

  /** Opens the app's window to process the song again (new lyrics, new notes). Everything is saved by then. The song stays open:
   * when the engine has changed it, call the handle's `reload`. Left out: no button. */
  processAgain?(): void;

  /** The tags of all songs, to choose from. Left out: only the usual ones are offered. */
  knownTags?(): Promise<readonly string[]>;

  /** Plays a YouTube video before it is chosen, sound and picture. Left out: no preview is offered. */
  readonly videoPreview?: VideoPreviewHost;

  /** Addresses of the open song's own video file, for the picture behind the preview; it is played without sound. The first one the web
   * view can show is taken. Left out, or none of them: the preview has the background or the cover. */
  songVideo?(): readonly string[];

  readonly settings: SettingsStore;
}

export interface VideoPreviewHost {
  /** Looks the video up and plays it into `box`, where the page is see-through. `changed` is called with every new view, not with the time.
   * The editor stops one before it starts the next. */
  start(videoId: string, box: HTMLElement, changed: (view: VideoPreviewView) => void): VideoPreview;
}

export interface VideoPreviewView {
  readonly state: 'loading' | 'playing' | 'paused' | 'ended' | 'failed';
  /** Why it failed, for the user. */
  readonly error: string | null;
  /** 0 while it is not known. */
  readonly lengthSec: number;
}

export interface VideoPreview {
  /** Now, from the core's clock. */
  positionSec(): number;
  /** Plays or pauses; after the end from the start. */
  toggle(): void;
  seek(sec: number): void;
  /** Ends everything, also a lookup; the box goes right after it. */
  stop(): void;
}

export type Direction = 'previous' | 'next';

/** Small texts kept by the app, not by the engine: the toolbar's layout, what is open beside the roll, when backups are made, the microphone, and for each song the flags, the notes and the view. */
export interface SettingsStore {
  read(key: string): Promise<string | null>;
  write(key: string, value: string): Promise<void>;
}

/** The keys in use. `session` is the engine's id of the song. */
export const settingKeys = {
  hiddenTools: 'editor.tools.hidden',
  backups: 'editor.backups',
  voices: 'editor.voices',
  /** What is open beside the piano roll. */
  panels: 'editor.panels',
  /** "off": what is dragged goes beat by beat, past what is near. */
  snapping: 'editor.snapping',
  flags: (session: string) => `editor.song.${session}.flags`,
  notes: (session: string) => `editor.song.${session}.notes`,
  view: (session: string) => `editor.song.${session}.view`,
  /** Which of the engine's doubts about the draft are settled. */
  doubts: (session: string) => `editor.song.${session}.doubts`,
} as const;
