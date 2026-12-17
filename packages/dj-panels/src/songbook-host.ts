/**
 * The guests' songbook, as `show` of crates/uk-app has it: `SongbookService::songbook()` for the status and the addresses, `code()` for the
 * code's squares. The app puts them together after every `SongbookNews::Changed`.
 */

/** As `uk_songbook::PublicLink`. */
export type PublicLink =
  /** The songbook is off, or on the Wi-Fi. */
  | { readonly state: 'off' }
  | { readonly state: 'connecting' }
  | { readonly state: 'reconnecting' }
  | { readonly state: 'open'; readonly url: string }
  /** `reason` is a text for the DJ. */
  | { readonly state: 'failed'; readonly reason: string };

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
  /** Guests come through the public link instead of the Wi-Fi. */
  readonly isPublic: boolean;
  readonly link: PublicLink;
  /** Why the last start failed, for the DJ. */
  readonly error: string | null;
}

export interface SongbookView {
  readonly status: SongbookStatus;
  /** `urls()`: this computer on every network it is in. */
  readonly urls: readonly string[];
  /** `code()?.qr`: the rows of the code's squares, true for a dark one, with the white edge. null: no guest can open it now. */
  readonly qr: readonly (readonly boolean[])[] | null;
  /** The code fills every open display, or the DJ's window (`FullScreenCode`) when there is none. */
  readonly isCodeFullScreen: boolean;
}

/** The functions of `uk_songbook::Songbook`, and one of the displays. */
export interface SongbookHost {
  /** Answers when the server runs, or when it is clear that it does not: `status.error` says why, and the panel shows it. */
  start(): Promise<void>;
  stop(): Promise<void>;
  setPublic(isPublic: boolean): Promise<void>;
  setPinEnabled(on: boolean): Promise<void>;
  regeneratePin(): Promise<void>;
  setRequestsOpen(open: boolean): Promise<void>;
  setAutoStart(on: boolean): Promise<void>;
  /**
   * Never kept. It goes off by itself: before a song's countdown, with the songbook, and when the last display closes (it does not move to the
   * DJ's window then: the DJ closed the screen it was meant for).
   */
  setCodeFullScreen(on: boolean): Promise<void>;
  /** For the next start. */
  setPort(port: number): Promise<void>;
}
