/**
 * Singing sessions and the scores kept with them. The app makes these from `uk_core::history`: the rules (what counts as a play, who sang, whose
 * name is whose, where an evening starts) stay there. Times are in UTC as chrono writes them, shares are 0 to 1.
 */

export interface SessionView {
  readonly id: number;
  /** null: it has none, and the day it started is shown. */
  readonly name: string | null;
  readonly startedAtUtc: string;
  /** null while it is open. */
  readonly endedAtUtc: string | null;
  /** `Performance`s in it. */
  readonly songs: number;
}

/** A player with a microphone: somebody could sing there. */
export interface SingerSlot {
  readonly playerId: number;
  /** blue, red, green or yellow: `--player-…` of the app's tokens. */
  readonly color: string;
  /** `PlayerConfig::singer_name`. */
  readonly name: string | null;
}

export interface SessionsView {
  readonly open: SessionView | null;
  /** Ended ones, the latest first. */
  readonly past: readonly SessionView[];
  /** Something was sung, in a session or not: the charts can be opened. */
  readonly hasScores: boolean;
  readonly singers: readonly SingerSlot[];
}

/** As `uk_core::history::ScorePoint`. */
export interface ScorePoint {
  /** An index into `ScoreLines.songs`. */
  readonly songIndex: number;
  readonly share: number;
}

/** As `uk_core::history::PersonLine`, with what its methods say. */
export interface PersonLine {
  readonly personKey: string;
  readonly displayName: string;
  /** At least one, by song. */
  readonly points: readonly ScorePoint[];
  readonly average: number;
  readonly best: number;
  readonly latest: number;
}

export interface ChartSong {
  readonly artist: string;
  readonly title: string;
  readonly startedAtUtc: string;
}

/** As `uk_core::history::ScoreLines`, with `evenings()` and only what the chart shows of a song. */
export interface ScoreLines {
  /** Oldest first. */
  readonly songs: readonly ChartSong[];
  /** Most songs first, then by name. */
  readonly people: readonly PersonLine[];
  /** The song index where each evening starts. */
  readonly evenings: readonly number[];
}

/** As `uk_core::history::SingerStats`. */
export interface SingerStats {
  readonly personKey: string;
  readonly displayName: string;
  readonly songs: number;
  readonly average: number | null;
  readonly best: number | null;
}

/** One of a song's `heard()` singers. */
export interface SungScore {
  readonly displayName: string;
  /** null: nothing could be scored. */
  readonly share: number | null;
  /** The session's best result is this one. */
  readonly isBest: boolean;
}

/** What is shown of a `Performance`. */
export interface SungSong {
  readonly artist: string;
  readonly title: string;
  readonly startedAtUtc: string;
  readonly sungSec: number;
  readonly finished: boolean;
  readonly speed: number;
  /** `counts_as_play()`: sung at least half way. */
  readonly countsAsPlay: boolean;
  readonly singers: readonly SungScore[];
}

/** As `uk_core::history::SessionSummary`, with `ScoreLines` of the same songs. */
export interface SessionSummaryView {
  /** In the order sung. */
  readonly songs: readonly SungSong[];
  readonly best: { readonly displayName: string; readonly share: number; readonly score: number; readonly artist: string; readonly title: string } | null;
  /** Best average first. */
  readonly singers: readonly SingerStats[];
  readonly scores: ScoreLines;
}

export interface SessionsHost {
  /** As typed: the core cleans it. Blank is no name. */
  startSession(name: string): Promise<void>;
  /** The id of the one that ended. null: none was open (a phone's DJ page ended it first). */
  endSession(): Promise<number | null>;
  /** With every letter. Blank is no name: the player is "Player 1" again. */
  setSingerName(playerId: number, name: string): Promise<void>;
  /** A running session's songs so far. */
  summaryOf(sessionId: number): Promise<SessionSummaryView>;
  /** null: all songs ever sung. */
  scoreLines(sessionId: number | null): Promise<ScoreLines>;
}
