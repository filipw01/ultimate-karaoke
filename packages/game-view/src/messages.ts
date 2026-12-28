/**
 * What the Rust core sends. Everything here is plain JSON, without NaN or infinity.
 *
 * Two times: **core time** (`…CoreSec`) is the core's own steady clock, which the app maps to `performance.now()`;
 * **song time** is in seconds of the song, 0 = its audio starts.
 */
import type { Difficulty, LyricsHiding, MicMark, NoteBarStyle, NoteTrack, PlaybackState, PlayerColor, SongTimeline } from './core.ts';

export interface ScreenPlayer {
  readonly playerId: number;
  /** Who holds the microphone, else the microphone's name. Never empty. */
  readonly name: string;
  /** "Microphone 2" when it has none. Never empty. */
  readonly micName: string;
  /** The microphone's colour and mark. */
  readonly color: PlayerColor;
  readonly mark: MicMark;
  /** The microphone is a phone. Sent only when it is. */
  readonly phone?: boolean;
}

/** When a setting changes. The names are those of the settings document. */
export interface SettingsMessage {
  readonly type: 'settings';
  readonly noteBarStyle: NoteBarStyle;
  readonly hideGridLines: boolean;
  /** For slow computers: no glows, stars, sparkles or shimmer. Hits still show by their border. */
  readonly reduceEffects: boolean;
}

export interface SongbookCode {
  readonly qr: readonly (readonly boolean[])[];
  readonly pin: string | null;
}

/** When the players or the songbook's address change. */
export interface DisplayMessage {
  readonly type: 'display';
  /** Everyone with a microphone, for the start view and "get ready". */
  readonly players: readonly ScreenPlayer[];
  /** `null`: the songbook is off. */
  readonly songbook: SongbookCode | null;
}

/** When the playback state, a countdown or the video changes. */
export interface StageMessage {
  readonly type: 'stage';
  readonly state: PlaybackState;
  /** 3, 2, 1 during the countdown. The core counts. */
  readonly countdown: number;
  /** 3, 2, 1 before the speed of a speed round falls back, else 0. */
  readonly speedDrop: number;
  /** A frame of the video is on the screen. Until then the picture is drawn. */
  readonly hasVideo: boolean;
}

/** One player who sings. */
export interface LaneInfo extends ScreenPlayer {
  /** Index into `voices`. */
  readonly voice: number;
  /** Chart name of this duet part. No single name for a merged lane. */
  readonly voiceName?: string | null;
  readonly micDelayMs: number;
}

/** When a song is loaded, and again at the start of every round: it forgets what was sung. */
export interface SongMessage {
  readonly type: 'song';
  readonly title: string;
  readonly artist: string;
  readonly bpm: number;
  readonly gapMs: number;
  readonly timeline: SongTimeline | null;
  /** The song's voices. Who sings both gets the merged track, sent as one more voice. */
  readonly voices: readonly NoteTrack[];
  /** Top to bottom. Empty: lyrics without notes. */
  readonly lanes: readonly LaneInfo[];
  /** Blind mode: the lanes show no notes to sing, only what is sung; no points until the result. Scored as usual. */
  readonly hideNotes: boolean;
  readonly hidePoints: boolean;
  /** The next song in the queue, for "then …"; `null`: none. */
  readonly nextTitle: string | null;
}

export interface LyricsMessage {
  readonly type: 'lyrics';
  readonly hiding: LyricsHiding;
}

/** 20 to 60 times a second while a song plays, and once when it pauses or continues. */
export interface TickMessage {
  readonly type: 'tick';
  /** When the two positions were read. */
  readonly atCoreSec: number;
  /** What the audience hears now: `latency_model::display_sec`. */
  readonly displaySec: number;
  /** The player's clock, for elapsed and remaining. */
  readonly clockSec: number;
  readonly speed: number;
  readonly running: boolean;
  /** Per lane, in the order of `lanes`. */
  readonly scores: readonly number[];
  /** Per lane, `mic_activity::level`: 0 at the gate, 1 at full. */
  readonly levels: readonly number[];
  /** The lanes, by index, whose phone sends nothing just now: in a call, locked, or gone from the Wi-Fi. Left out when none. */
  readonly silent?: readonly number[];
  /**
   * Beats judged since the last tick, four numbers each: lane, beat, 1 right or 0 wrong, row pitch (`PitchTick`). Silent
   * ones are left out, the same beat may come again. The first tick after `song` carries all so far.
   */
  readonly beats: readonly number[];
}

/** When a lane's phrase ends, for ratings from 6 up and for full phrases. */
export interface PhraseMessage {
  readonly type: 'phrase';
  readonly lane: number;
  /** Display time. */
  readonly atSec: number;
  /** `phrase_rating::rate`: 6 great, 7 awesome, 8 perfect. */
  readonly rating: number;
  /** Every beat right: the stars burst. */
  readonly full: boolean;
}

/** What the singers' lines of the result's graph share; each one's points are in their row. Times are song time. */
export interface ScoreGraph {
  /** Where the round began and where it stopped. */
  readonly startSec: number;
  readonly endSec: number;
  /** Rising, from the start to the stop, about two a second. */
  readonly atSec: readonly number[];
  /** From and to, for each part that was jumped over. */
  readonly skipped: readonly (readonly [number, number])[];
}

export interface ScoreRow extends ScreenPlayer {
  readonly score: number;
  /** The most this player could have had until the end or the stop. */
  readonly possibleScore: number;
  readonly notesHitPercent?: number | null;
  readonly goldenHit?: number;
  readonly goldenTotal?: number;
  /** One-based line number. Ratings are in 0..8. */
  readonly bestLine?: number | null;
  readonly bestLineRating?: number | null;
  readonly rating?: number | null;
  /** 0 or 1 for a duet part, -1 for both, null for a solo. */
  readonly voice?: number | null;
  readonly voiceName?: string | null;
  /** The best singers share place 1. */
  readonly place: number;
  /** What this player sang on. */
  readonly difficulty: Difficulty;
  /** How the score grew: one for each of the graph's times, also when the points were hidden during the song. */
  readonly points: readonly number[];
}

export interface Standing {
  readonly name: string;
  readonly color: PlayerColor;
  readonly mark: MicMark;
  readonly score: number;
}

export interface NextSong {
  readonly title: string;
  readonly artist: string;
  readonly singers: readonly string[];
}

/** Before the state becomes `Score`. All players of the song, by number. */
export interface ScoreMessage {
  readonly type: 'score';
  readonly tonight?: readonly Standing[];
  readonly next?: NextSong | null;
  /** When the scores start to count up. */
  readonly atCoreSec: number;
  readonly rows: readonly ScoreRow[];
  readonly graph: ScoreGraph;
  /** Elapsed time of an early stop; `null`: sung through. */
  readonly stoppedAtSec: number | null;
  /** Parts were jumped over: they count for nobody. */
  readonly skippedNotes: boolean;
  readonly speed: number;
  /** At least half of the song was sung, or it was sung through: else it is in nobody's charts. */
  readonly countsAsPlay: boolean;
}

/** When the sync test starts, its latency changes or it ends. */
export interface SyncTestMessage {
  readonly type: 'syncTest';
  readonly running: boolean;
  /** `null`: no click yet. */
  readonly firstClickCoreSec: number | null;
  readonly latencyMs: number;
}

export type GameMessage =
  | SettingsMessage | DisplayMessage | StageMessage | SongMessage | LyricsMessage | TickMessage | PhraseMessage | ScoreMessage
  | SyncTestMessage;
