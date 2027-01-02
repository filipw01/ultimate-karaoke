/**
 * What the engine's API takes and returns, from the endpoints in creator/backend/main.py (they return plain dicts, so
 * nothing but this file and those functions says what is in them). `null` is Python's None.
 */

export interface Ok {
  status: 'ok';
}

/** `#TAGS` without `Draft`, and whether `Draft` is in it. */
export interface TagsAndDraft {
  tags: string[];
  draft: boolean;
}

/** A duet's singers. */
export interface SingerNames {
  p1: string;
  p2: string;
}

// ─── Health and setup ──────────────────────────

export interface Health {
  status: 'ok';
  /** The app version the engine was started with, "dev" when started by hand. */
  version: string;
  /** Which engine this is: the app's own or one started by hand. */
  pid: number;
  data_dir: string;
  models: { pitch: string; alignment: string; demucs: boolean };
  /** Started with `--ask-before-downloads`: it fetches nothing by itself. What needs something fails with the list of it. */
  asks_before_downloads: boolean;
}

export type SetupStep = 'ffmpeg' | 'whisperx' | 'demucs' | 'wav2vec2' | 'aligner' | 'pitch' | 'notes';

/** Which parts are installed. */
export interface SetupStatus extends Record<SetupStep, boolean> {
  missing_packages: string[];
  ready: boolean;
}

/** "error" is about one step; the others go on. "complete" is the last event. */
export type SetupEvent =
  | { type: 'progress' | 'done' | 'error'; step: SetupStep | ''; message: string; percent?: number }
  | { type: 'complete' };

/** Something the engine downloads once and keeps. */
export interface EngineDownload {
  id: string;
  name: string;
  used_for: string;
  source: string;
  bytes: number;
  licence: string;
  non_commercial: boolean;
  /** The setup gets it; the others come with the first song that needs them. */
  in_setup: boolean;
  installed: boolean;
}

/** One download somebody said yes to. "done" and "error" are the last ones. */
export type DownloadEvent =
  | { phase: 'download'; percent: number; /** Bytes. */ done: number; total: number }
  | { phase: 'done'; download: EngineDownload }
  | { phase: 'error'; message: string };

/** With an engine that asks first: what has to be downloaded before this can go on. */
export interface NeedsDownloads {
  downloads?: EngineDownload[];
}

/** How a song is going to be made; what isn't given has its default. */
export interface SongChoices {
  language: string;
  language2?: string;
  separate?: SeparationEngine;
  lyrics?: StepSettings['lyrics']['source'];
  model?: StepSettings['lyrics']['model'];
  align?: StepSettings['align']['engine'];
  /** As `StepSettings.lyrics.word_times`. */
  word_times?: boolean;
  /** It comes from a link. */
  youtube?: boolean;
}

// ─── Sessions ──────────────────────────────────

/** "created", "uploaded", "extracting_vocals", "vocals_extracted", "extraction_failed", "lyrics_submitted",
 * "generating", "generated", "generation_failed", "cancelled", … */
export type SessionStatus = string;

export interface SessionRow extends TagsAndDraft {
  id: string;
  artist: string;
  title: string;
  status: SessionStatus;
  /** Unix seconds. */
  created_at: number;
  has_result: boolean;
  queue_active: boolean;
  duet: SingerNames | null;
}

/** An editor's cleanup range, where the vocals are muted or were recorded again. */
export interface CleanupSegment {
  start_ms: number;
  end_ms: number;
  patched?: boolean;
}

/** One syllable's timing, one per note. The fields after `method` depend on the aligner. */
export interface SyllableTiming {
  syllable: string;
  /** Seconds in the song. */
  start: number;
  end: number;
  confidence: number;
  is_rap: boolean;
  method: string;
  line_index?: number;
  /** Only in an imported chart's timings. */
  midi_note?: number;
  split_method?: string;
  low_confidence?: boolean;
  letters?: [letter: string, start: number][];
}

/** A finished chart without its large fields. */
export interface ResultSummary {
  txt_file: string | null;
  midi_file: string | null;
  summary_file: string | null;
  bpm: number;
  gap_ms: number;
  beat_phase_sec?: number;
  syllable_count: number;
  audio_duration: number;
  pitch_method: string;
  alignment_method: string;
  elapsed_seconds: number;
  cleanup_segments?: CleanupSegment[];
  cleaned_vocal_path?: string | null;
  cleaned_vocal_file?: string | null;
  /** Unix seconds. */
  cleanup_audio_generated_at?: number;
  /** The ranges `cleaned_vocal_file` was made for. */
  cleaned_for_segments?: CleanupSegment[];
  corrected_txt_file?: string;
  has_edits?: boolean;
  edit_count?: number;
  last_saved?: number;
  ms_comparison?: TimingComparison;
}

/** A finished chart as the session stores it. */
export interface SessionResult extends ResultSummary {
  syllable_timings: SyllableTiming[];
  ultrastar_content: string;
  pitch_data?: unknown;
}

/** How a generated chart's syllables fit the reference chart's. Without a match only the first four fields. */
export interface TimingComparison {
  matched: number;
  total_ai: number;
  total_ref: number;
  message?: string;
  ref_bpm?: number;
  ref_gap_ms?: number;
  mean_error_sec?: number;
  median_error_sec?: number;
  mean_drift_sec?: number;
  max_error_sec?: number;
  within_100ms?: number;
  within_200ms?: number;
  within_500ms?: number;
  within_1s?: number;
  over_1s?: number;
  over_2s?: number;
  pct_within_200ms?: number;
  pct_within_500ms?: number;
  details?: unknown[];
}

export interface ResumedSession extends Ok {
  session_id: string;
  filename: string;
  has_vocals: boolean;
  vocals_filename: string | null;
  has_original: boolean;
  has_instrumental: boolean;
  instrumental_filename: string | null;
  has_lyrics: boolean;
  lyrics: string | null;
  artist: string;
  title: string;
  language: string;
  language2: string | null;
  genre: string;
  year: string;
  edition: string;
  creator: string;
  vocals_header: string;
  instrumental_header: string;
  syllable_count: number;
  line_count: number;
  has_result: boolean;
  result: SessionResult | null;
}

export interface ImportedSession extends Ok {
  session_id: string;
  filename: string;
  artist: string;
  title: string;
  language: string;
  language2: string | null;
  syllable_count: number;
  line_count: number;
  bpm: number;
  gap_ms: number;
  has_lyrics: true;
  lyrics: '';
  has_result: true;
  has_vocals: boolean;
  has_original: boolean;
  duet: SingerNames | null;
  result: SessionResult;
}

/** A copy of the newest session (a tool for development). */
export interface ResumedLastSession extends Ok {
  session_id: string;
  from_session: string;
  filename: string;
  has_lyrics: boolean;
  lyrics: string | null;
  artist: string;
  title: string;
  language: string;
  syllable_count: number;
  line_count: number;
  whisper_words: number;
  reference: { filename: string; notes_count: number; bpm: number; gap: number } | null;
  has_result: boolean;
  has_vocals: boolean;
  has_original: boolean;
}

export interface SessionMetadata extends Ok {
  artist: string;
  title: string;
  language: string | null;
  language2: string | null;
  /** The audio file's new name. */
  filename: string;
}

// ─── Song library, output and tags ─────────────

/** A library chart as the file once was. The app keeps it when it writes the file. */
export interface LibraryOriginal {
  /** Names the version. */
  copy: string;
  /** Unix seconds. */
  time: number;
  bytes: number;
  /** The file is this version now. */
  current: boolean;
}

export interface LibraryOriginals {
  /** Newest first; the last is the file as the app first found it. Empty: the app never wrote the file. */
  originals: LibraryOriginal[];
  /** The project of this chart, if it has one. */
  session_id: string | null;
}

/** A chart in the songs folder; the header values as text. */
export interface LibraryChart extends TagsAndDraft {
  /** The path inside the songs folder, with forward slashes. */
  chart: string;
  artist: string;
  title: string;
  creator: string;
  year: string;
  language: string;
  genre: string;
  edition: string;
  bpm: string;
  gap: string;
}

export type AudioFormat = 'mp3' | 'ogg';

export interface SongSettings {
  folder: string;
  video_height: number;
  audio_format: AudioFormat;
}

/** The song's game-ready folder. */
export interface SongOutput {
  /** The chart in it, not the folder. Null: the song was never saved there. */
  path: string | null;
  saving: boolean;
  error: string | null;
  video_status: string | null;
  include_video: boolean;
  video_url: string;
  video_gap: number;
}

/** The video fields are only used together with `include_video`. */
export interface SongOutputOptions {
  include_video?: boolean;
  video_url?: string;
  video_gap?: number;
  retry_video?: boolean;
}

// ─── Upload and processing queue ───────────────

/** The song's names as the engine has them after new audio. */
export interface SongDetails {
  artist: string;
  title: string;
  /** False until the user has checked names and language. */
  song_confirmed: boolean;
  language: string | null;
  language2: string | null;
}

export interface UploadedAudio extends Ok, SongDetails {
  session_id: string;
  filename: string;
  size: number;
}

export interface UploadedVocals extends Ok, SongDetails {
  session_id: string;
}

export interface UploadedMix extends UploadedVocals {
  filename: string;
}

export interface RemainingAudio extends Ok {
  has_original: boolean;
  has_vocals: boolean;
}

export type QueueState = 'waiting' | 'downloading' | 'separating' | 'lyrics' | 'generating' | 'ready' | 'failed';

/** The steps of a song, in the order they run. What each one works on: creator/backend/services/pipeline_steps.py. */
export type ProcessingStep = 'download' | 'separate' | 'lyrics' | 'tempo' | 'pitch' | 'align' | 'notes' | 'write';

export interface GenerationProgress {
  /** One of the five from "tempo" on; in the queue also "separate". */
  step: ProcessingStep;
  /** Null while the step can't count. */
  percent: number | null;
}

/** What a song can choose for each step. */
export interface StepSettings {
  download: { url: string };
  separate: { engine: SeparationEngine };
  lyrics: {
    /** "usdb" (the default): a chart from USDB that fits the recording, in place of all later steps; without one as "lrclib". Only for a song
     * without a chart, unless it is named. "text": the ones in `text`. "chart": words, syllables and line breaks of the chart the song has now; status 400 if it has none. A retry
     * that names a source forgets the other lyrics settings: send them with it. */
    source: 'usdb' | 'lrclib' | 'whisper' | 'youtube' | 'text' | 'chart';
    /** For "whisper". */
    model: 'fast' | 'balanced' | 'large-v3';
    /** For "whisper": how long a passage it hears at once, each of which becomes a line: whole seconds, 2 to 30. Without it 30, for songs in
     * two languages 8. */
    passage_seconds: number;
    /** For "whisper": also when each word is sung (the default). Only the alignment "legacy" uses it, and it needs the language's word model. */
    word_times: boolean;
    text: string;
    /** `text` is already split into syllables. */
    hyphenated: boolean;
    language: string;
    language2: string;
  };
  tempo: {};
  pitch: { engine: 'fcpe' | 'pyin' };
  /** "legacy": with Whisper's word times. */
  align: { engine: 'ctc' | 'legacy' | 'energy' };
  notes: { engine: 'game' | 'fcpe'; melisma: boolean; hold_notes: boolean; trim_consonants: boolean };
  write: {};
}

/** A song's own settings; a step or setting that isn't there has its default. */
export type SongStepSettings = { [S in ProcessingStep]?: Partial<StepSettings[S]> };

/** Changes of them; null goes back to the default. */
export type StepSettingsChanges = {
  [S in ProcessingStep]?: { [K in keyof StepSettings[S]]?: StepSettings[S][K] | null };
};

/** One step of a queued song: what it ran with, or will run with while it waits. */
export type QueueStep = {
  [S in ProcessingStep]: {
    step: S;
    /** "waiting": not run yet, or to run again. "skipped": the chart came from USDB. */
    state: 'waiting' | 'running' | 'done' | 'failed' | 'skipped';
    /** Without the `text` of lyrics. */
    settings: Partial<StepSettings[S]>;
    /** The last run took its output from before. */
    reused: boolean;
    /** How long it took. */
    seconds: number | null;
    error: string | null;
    /** The last log lines of a failed step. */
    log?: string[];
    /** Of "write": how sure the engine is of the chart. Not there for one that was made before it had this. */
    quality?: Quality;
    /** Of "lyrics": the chart is USDB's, and its GAP was moved by this much to fit the recording. */
    usdb?: { id: number; shift_ms: number };
  } & NeedsDownloads;
}[ProcessingStep];

/** A line of the draft, counted from 1 as in the chart. */
export interface DraftLine {
  line: number;
  /** In the song. */
  start_ms: number;
  syllables: number;
}

/** What the engine knows about how sure a draft is (creator/docs/architecture/pipeline.md, "Quality notes"). `doubtsOf` says what is worth a look. */
export interface Quality {
  syllables: number;
  /** With the held ones (`~`). */
  notes: number;
  /** Notes whose pitch came from GAME. */
  game_notes: number;
  /** Share of the syllables per alignment method. */
  methods: Record<string, number>;
  /** `lines`: all with a syllable the aligner was unsure about; `low`: how many of them; `confidence`: the lowest. */
  low_confidence: { syllables: number; share: number; lines: (DraftLine & { low: number; confidence: number })[] };
  /** `median` and `longest` in syllables; `long`: far longer than the rest, or than anybody sings. */
  lines: { count: number; median: number; longest: number; long: DraftLine[] };
  voice: {
    sung_sec: number;
    /** Singing that no note covers. */
    without_note_sec: number;
    /** Notes where nobody sings. */
    notes_without_voice: number;
    /** Over a second. */
    longest_gap: { start_ms: number; end_ms: number } | null;
  };
  tempo: {
    song_bpm: number;
    chart_bpm: number;
    chart_factor: number;
    refined: boolean;
    /** What each beat tracker said; null with a tempo from before the engine kept this. */
    heard: number[] | null;
    /** How many of them had to be, to come between 80 and 180. */
    halved: number | null;
    doubled: number | null;
  };
}

/** The song asked for and the one LRCLIB's lyrics are filed under. `same_…`: but for case, accents and punctuation. */
export interface LyricsMatch {
  asked: { artist: string; title: string };
  found: { artist: string; title: string; album: string; duration: number | null; id: number | null };
  same_artist: boolean;
  same_title: boolean;
}

/** What the engine holds in memory. */
export interface EngineMemory {
  /** Null outside Linux. */
  resident_mb: number | null;
  /** The kinds of models that are loaded. */
  loaded: string[];
  /** The queue is processing a song. */
  working: boolean;
}

export interface ReleasedMemory {
  /** The queue works: it is done when that stops. */
  waiting: boolean;
  released: { model: string; mb: number | null }[];
  resident_mb: { before: number | null; after: number | null };
}

export interface Queue {
  items: QueueItem[];
  /** The worker stops after the step that is running. A restart of the engine ends the pause. */
  paused: boolean;
}

export interface QueueItem extends TagsAndDraft, NeedsDownloads {
  id: string;
  filename: string;
  /** Unix seconds. */
  added: number;
  /** When it was queued again. */
  queued?: number;
  state: QueueState;
  error?: string;
  /** A code for `error` or `autosave_error` (services/failure_reason.py); null: only the sentence says it. */
  reason?: string | null;
  /** All eight, in order. */
  steps: QueueStep[];
  /** The steps a retry still has to run. */
  rerun?: ProcessingStep[];
  artist: string | null;
  title: string | null;
  alignment: string | null;
  progress: GenerationProgress | null;
  /** The chart in the songs folder. */
  song_path: string | null;
  /** The library song's chart it was opened from (absolute path). */
  library_chart: string | null;
  /** Why the chart couldn't be written to the song's folder. The state stays "ready"; null again after a save that worked. */
  autosave_error: string | null;
  /** null: the lyrics aren't from LRCLIB. */
  lyrics_match: LyricsMatch | null;
}

export interface RetryRequest {
  /** Where to start; without it at the step that failed. What depends on it or on a changed setting runs again too. */
  from_step?: ProcessingStep;
  settings?: StepSettingsChanges;
  /** Yes, a chart that is marked done (no draft) may be replaced; else the status is 409. */
  replace_done?: boolean;
}

export interface RetryPlan {
  rerun: ProcessingStep[];
  reused: ProcessingStep[];
  /** The song's own settings with the changes. */
  settings: SongStepSettings;
}

export interface RetriedSongs {
  queued: ({ id: string } & RetryPlan)[];
  /** The songs that can't be retried, and why. */
  refused: { id: string; status: number; detail: string }[];
}

// ─── Vocals ────────────────────────────────────

export type SeparationEngine = 'demucs' | 'roformer';

export interface ExtractedVocals extends Ok {
  session_id: string;
  vocal_url: string;
}

export interface ExtractionEvent extends NeedsDownloads {
  /** "downloading": the RoFormer model, the first time. "done", "error" and "cancelled" are the last ones. */
  phase: 'loading' | 'downloading' | 'separating' | 'heartbeat' | 'done' | 'error' | 'cancelled';
  message: string;
  elapsed?: number;
  percent?: number;
  vocal_url?: string;
}

// ─── YouTube ───────────────────────────────────

export interface YouTubeVideo {
  url: string;
  title: string;
  channel: string;
  duration: number | null;
  song: { artist: string; title: string };
  thumbnail: string;
}

export interface YouTubeDetails {
  video_id: string;
  url: string | null;
  video_title: string;
  channel: string;
  duration: number | null;
  thumbnail: string | null;
  language: string | null;
  subtitle_languages: string[];
  artist: string;
  title: string;
}

/** "tools": getting yt-dlp ready. */
export type YouTubeProgressPhase = 'tools' | 'download' | 'convert' | 'subtitles';

export interface YouTubeProgressEvent {
  phase: YouTubeProgressPhase;
  message: string;
  percent?: number | null;
}

export interface YouTubeErrorEvent extends NeedsDownloads {
  phase: 'error';
  message: string;
}

export interface YouTubeAudioDone extends SongDetails {
  phase: 'done';
  message: string;
  session_id: string;
  filename: string;
  url: string;
  thumbnail: string | null;
}

export interface YouTubeVideoDone {
  phase: 'done';
  message: string;
  filename: string | null;
  size: number;
}

/** "done" and "error" are the last ones. */
export type YouTubeEvent<Done> = Done | YouTubeErrorEvent | YouTubeProgressEvent;

export interface SubtitleTrack {
  lang: string;
  auto: boolean;
  language: string;
  label: string;
}

export interface YouTubeSubtitles {
  tracks: SubtitleTrack[];
  track: SubtitleTrack | null;
  text: string;
  /** Why there are none. */
  message?: string;
  /** When they seem to be a translation. */
  warning?: string | null;
}

// ─── USDB ──────────────────────────────────────

export interface UsdbAccount {
  username: string;
  configured: boolean;
  /** The user signed out here: the app doesn't lend its login again by itself. */
  signed_out?: boolean;
}

export interface UsdbChart {
  id: number;
  artist: string;
  title: string;
  edition: string;
  language: string;
  creator: string;
  year: string;
  golden_notes: boolean;
  views: number;
  url: string;
  /** 0–1. */
  score: number;
  /** The engine has listened: it is timed to another recording. */
  unfit?: boolean;
}

export interface UsdbMatches {
  status: 'ok' | 'skipped' | 'no_account' | 'login_failed' | 'unavailable';
  matches: UsdbChart[];
  message?: string;
}

export interface UsdbApplied extends Ok {
  song_id: number;
  note_count: number;
}

// ─── Lyrics ────────────────────────────────────

export interface Transcription {
  text: string;
  lines: number;
  words: number;
  language: string;
  language_name: string;
  model: string;
  alignment: string;
  char_timestamps: number;
}

export interface TranscriptionDone extends Transcription {
  phase: 'done';
  message: string;
}

export type TranscriptionEvent =
  | TranscriptionDone
  | ({ phase: 'loading' | 'transcribing' | 'heartbeat' | 'error' | 'cancelled'; message: string } & NeedsDownloads);

export interface SubmittedLyrics extends Ok {
  session_id: string;
  syllable_count: number;
  line_count: number;
  preview: { line: number; syllables: string[] }[];
}

export interface SongMatch {
  artist: string;
  title: string;
  album: string;
  duration: number | null;
  length_match: boolean | null;
  score: number;
}

export interface IdentifiedSong {
  proposal: { artist: string; title: string };
  matches: SongMatch[];
  names: string[];
  song_duration: number | null;
}

export type LyricsSide = 'left' | 'right';
export type LyricsSourceName = 'lrclib' | 'youtube' | 'vocals' | 'cleaned';

export interface LyricsSource {
  text?: string;
  /** Colour highlights; the interface decides what is in them. */
  marks?: object[];
  /** Line numbers with a divider. */
  dividers?: number[];
  info?: { message?: string; [key: string]: unknown } | null;
}

type LyricsSides = Record<LyricsSide, Partial<Record<LyricsSourceName, LyricsSource>>>;

export interface LyricsSources {
  sides: LyricsSides;
  tabs: Partial<Record<LyricsSide, LyricsSourceName>>;
  artist: string;
  title: string;
  language: string | null;
  language2: string | null;
  song_confirmed: boolean;
  has_youtube: boolean;
}

/** Only the given fields change. */
export interface LyricsSourcesUpdate {
  sides?: Partial<LyricsSides>;
  tabs?: Partial<Record<LyricsSide, LyricsSourceName>>;
}

export interface FoundLyrics {
  text: string;
  lines: number;
  synced: boolean;
  /** Seconds. */
  line_starts: number[];
  track: string;
  artist: string;
  album: string;
  duration: number | null;
  id: number | null;
}

/** With `found`, the best match's fields are in the object itself. */
export type LyricsSearch = { candidates: (FoundLyrics & { score: number; length_match: boolean | null })[]; song_duration: number | null }
  & (({ found: true; match: LyricsMatch } & FoundLyrics) | { found: false; match: null });

export interface HyphenatedLyrics extends Ok {
  pyphen_available: boolean;
  hyphenated: string;
  lines: { original: string; hyphenated: string; syllable_count: number; language?: string }[];
  total_syllables: number;
  language: string;
  method: string;
}

// ─── Generation ────────────────────────────────

export interface GeneratedChart extends Ok {
  session_id: string;
  bpm: number;
  gap_ms: number;
  syllable_count: number;
  audio_duration: number;
  pitch_method: string;
  alignment_method: string;
  elapsed_seconds: number;
  /** Paths that start with /api. Without pitch and alignment only `txt` and `vocals`. */
  files: { txt: string; vocals: string; midi?: string; summary?: string };
  ultrastar_preview: string;
  ms_comparison?: TimingComparison | null;
}

export interface FinishedGeneration extends ResultSummary {
  status: 'ok';
  session_id: string;
  ultrastar_preview: string;
}

export type GenerationResult =
  | FinishedGeneration
  | { status: 'error'; current_status: SessionStatus; message: string }
  | { status: 'cancelled'; current_status: SessionStatus }
  | { status: 'pending'; current_status: SessionStatus; progress: GenerationProgress | null };

export type GenerationEvent =
  | { type: 'ping'; status: SessionStatus }
  | { type: 'error'; message: string }
  | (FinishedGeneration & { type: 'done' });

export interface EmptyChart extends Ok {
  session_id: string;
  bpm: number;
  gap_ms: number;
  audio_duration: number;
  ultrastar_preview: string;
}

// ─── Editor ────────────────────────────────────

export interface PitchFrame {
  beat: number;
  pitch: number;
}

export interface PitchLine {
  frames: PitchFrame[];
  /** The audio address it was computed from. */
  source_url: string;
}

/** Blue: the vocals; green: the recorded parts. */
export type PitchLineKind = 'blue' | 'green';

export interface EditorData extends Ok {
  session_id: string;
  bpm: number;
  gap_ms: number;
  beat_phase_ms: number;
  audio_duration: number;
  syllable_timings: SyllableTiming[];
  ultrastar_content: string;
  vocal_url: string;
  has_vocals: boolean;
  has_original: boolean;
  has_edits: boolean;
  edit_count: number;
  /** Unix seconds. */
  last_saved: number | null;
  cleanup_segments: CleanupSegment[];
  cleaned_audio_available: boolean;
  has_vocal_splice: boolean;
  has_original_demucs: boolean;
  has_edited_vocal: boolean;
  pitch_line_blue: PitchLine | null;
  pitch_line_green: PitchLine | null;
}

/** A note or a line break as the editor saves it (`ChartElement` of @uk/chart fits). */
export type EditorNote =
  | { type: 'break'; startBeat: number; singer?: 1 | 2 | 'both' }
  | {
    type?: 'normal' | 'golden' | 'rap' | 'freestyle';
    startBeat: number;
    duration: number;
    pitch: number;
    syllable: string;
    isRap?: boolean;
    isGolden?: boolean;
    isFreestyle?: boolean;
    singer?: 1 | 2 | 'both';
  };

export interface HeaderEntry {
  key: string;
  value: string;
}

export interface SavedEditor extends Ok {
  session_id: string;
  note_count: number;
  edit_count: number;
  last_saved: number;
  txt_file: string;
}

export interface LiveWords extends Ok {
  session_id: string;
  start_sec: number;
  end_sec: number;
  window_sec: number;
  method: string;
  has_transcription: boolean;
  words: { word: string; start: number; end: number; score: number }[];
  message: string;
}

export interface CleanedAudio extends Ok {
  session_id: string;
  cleaned_audio_file: string;
  sample_rate: number;
  num_samples: number;
  segments_muted: number;
}

/** The audio a range is taken from; anything else counts as "vocals", the vocals before any edit. */
export type SegmentAudioSource = 'vocals' | 'edited' | 'original';

export interface SegmentPreviewRequest {
  start_ms: number;
  end_ms: number;
  /** "auto" to recognise it. */
  language?: string;
  /** Sent by the editor; the engine doesn't read it and always uses the medium model. */
  model_preset?: string;
  audio_source?: SegmentAudioSource;
  source_type?: string;
}

/** The lyrics heard in a range or a recording. */
export interface SegmentPreview extends Ok {
  lyrics_lines: string[];
  confidence: number | null;
  engine: string;
  source_type: string;
  audio_source: SegmentAudioSource | 'recording_upload';
  /** Not for an uploaded recording. */
  start_ms?: number;
  end_ms?: number;
  duration_ms?: number;
}

export interface SegmentGenerateRequest {
  start_ms: number;
  end_ms: number;
  lyrics: string;
  language?: string;
  audio_source?: SegmentAudioSource;
}

export interface GeneratedNote {
  id: number;
  startBeat: number;
  duration: number;
  pitch: number;
  syllable: string;
  isRap: boolean;
  confidence: number;
  original: { startBeat: number; duration: number; pitch: number };
}

/** The end beat is there as in the older format; the song's file has only the start. */
export interface GeneratedBreak {
  id: number;
  type: 'break';
  startBeat: number;
  endBeat: number;
}

export interface GeneratedSegment extends Ok {
  notes: (GeneratedNote | GeneratedBreak)[];
  syllable_timings: SyllableTiming[];
  start_ms: number;
  end_ms: number;
  audio_source: SegmentAudioSource;
}

export interface VibratoRequest {
  start_ms: number;
  end_ms: number;
  audio_source?: SegmentAudioSource;
  min_duration_sec?: number;
  target_slice_sec?: number;
  max_segments?: number;
  min_pitch_span?: number;
  min_run_frames?: number;
}

export interface VibratoSuggestion extends Ok {
  audio_source: SegmentAudioSource;
  start_ms: number;
  end_ms: number;
  segments: { start_sec: number; end_sec: number; pitch: number }[];
}

/** `recording` belongs to "splice". */
export type VocalEdit =
  | { op: 'create' | 'delete' }
  | { op: 'mute' | 'restore'; start_ms: number; end_ms: number }
  | { op: 'splice'; start_ms: number; end_ms: number; recording: Blob; playback_rate?: number };

export interface EditedVocal extends Ok {
  op: VocalEdit['op'];
}

export interface RestoredSegment extends Ok {
  patched_vocal_file?: string;
  /** "no original vocal to restore from": nothing was done. */
  note?: string;
}

export interface SavedMicTrail extends Ok {
  filename: string;
  audioFile?: string;
}

export interface Backup {
  /** Unix milliseconds; names the backup. */
  ts: number;
  filename: string;
  size_bytes: number;
  is_auto: boolean;
}

export interface RestoredBackup extends Ok {
  bpm: number;
  gap_ms: number;
  ultrastar_content: string;
}

// ─── Storage ───────────────────────────────────

export interface StoredFile {
  label: string;
  path: string;
  size: number;
}

export interface UnlistedFile {
  path: string;
  name: string;
  size: number;
}

export interface StorageInfo extends Ok {
  data_dir: string;
  sessions_dir: string;
  downloads_dir: string;
  uploads_dir: string;
  sessions: {
    id: string;
    artist: string;
    title: string;
    status: SessionStatus;
    queue_active: boolean;
    created_at: number;
    total_size_bytes: number;
    files: StoredFile[];
    backup_files: StoredFile[];
  }[];
  orphan_files: UnlistedFile[];
  orphan_size_bytes: number;
  debug_files: UnlistedFile[];
  debug_size_bytes: number;
  models: { name: string; path: string; size: number; present: boolean; in_use?: boolean; use?: string }[];
}

export interface CleanupReport extends Ok {
  deleted: string[];
  errors: { file: string; error: string }[];
}

// ─── Audio, export and song files ──────────────

/** "cleaned": the vocals with the cleanup ranges muted; "demucs": the separation before any edit. */
export type AudioType = 'original' | 'vocals' | 'edited' | 'instrumental' | 'cleaned' | 'demucs';


export type ExportKind = 'txt' | 'usdb' | 'midi' | 'summary' | 'vocals' | 'edited' | 'instrumental' | 'original'
  | 'cover' | 'background' | 'video' | 'zip';

/** What goes into a song folder or a ZIP; what isn't named is included. */
export type ExportInclude = Partial<Record<'midi' | 'summary' | 'vocals' | 'edited' | 'instrumental' | 'video', boolean>>;

export interface ExportedFiles extends Ok {
  /** Paths that start with /api. */
  files: { txt: string; midi: string; summary: string; vocals: string };
}

export interface SongAssets {
  video_filename: string;
  video_gap: number;
  video_size: number | null;
  cover_ext: string;
  background_ext: string;
  library_song: boolean;
  youtube_url: string;
  genre: string;
  year: string;
  edition: string;
  creator: string;
  vocals_header: string;
  instrumental_header: string;
}

export interface SongAssetsUpdate {
  video_filename?: string | null;
  video_gap?: number | null;
  youtube_url?: string | null;
  genre?: string;
  year?: string;
  edition?: string;
  creator?: string;
  vocals_header?: string;
  instrumental_header?: string;
}
