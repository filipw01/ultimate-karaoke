/**
 * The guests' songbook, as `show` of crates/uk-app has it: `SongbookService::songbook()` for the status and the addresses, `code()` for the
 * code's squares. The app puts them together after every `SongbookNews::Changed`.
 */

/** As `uk_songbook::SongbookStatus`. */
export interface SongbookStatus {
  readonly isRunning: boolean;
  /** The one it listens on, or will. */
  readonly port: number;
  readonly pinEnabled: boolean;
  readonly pin: string;
  readonly autoStart: boolean;
  /** Guests may ask for songs, not only browse. */
  readonly requestsOpen: boolean;
  /** Why the last start failed, for the DJ. */
  readonly error: string | null;
}

export interface SongbookView {
  readonly status: SongbookStatus;
  /** `urls()`: this computer on every network it is in. */
  readonly urls: readonly string[];
  /** `code()?.qr`: the rows of the code's squares, true for a dark one, with the white edge. null: no guest can open it now. */
  readonly qr: readonly (readonly boolean[])[] | null;
  /** The code fills the window: `FullScreenCode`. */
  readonly isCodeFullScreen: boolean;
}

/** The functions of `uk_songbook::Songbook`, and one of the game's. */
export interface SongbookHost {
  /** Answers when the server runs, or when it is clear that it does not: `status.error` says why, and the panel shows it. */
  start(): Promise<void>;
  stop(): Promise<void>;
  setPinEnabled(on: boolean): Promise<void>;
  regeneratePin(): Promise<void>;
  setRequestsOpen(open: boolean): Promise<void>;
  setAutoStart(on: boolean): Promise<void>;
  /** Never kept. It goes off by itself before a song's countdown and with the songbook. */
  setCodeFullScreen(on: boolean): Promise<void>;
  /** For the next start. */
  setPort(port: number): Promise<void>;
}
