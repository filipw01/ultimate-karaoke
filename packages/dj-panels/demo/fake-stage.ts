/** A song on stage that only pretends: the states and rules of uk_core::playback, a clock, and singers that are made up. */
import type { Meter } from '../src/audio-host.ts';
import type { GamePlayerHost, GamePlayerView, Levels, LyricsHiding, PlaybackState, StagePosition, StageSinger, StageSong } from '../src/player-host.ts';

const LENGTH_SEC = 88;
/** Nothing is sung before: a long intro. */
const FIRST_LYRICS_SEC = 20;
export const SONG: StageSong = {
  title: 'All Five Kinds', artist: 'The Fixtures', voice1: null, voice2: null, isFavourite: false, isBroken: false, requestedBy: { guest: 'Ola & Marek', isFromBefore: false },
};
export const DUET: StageSong = { ...SONG, title: 'A Duet With a Title That Is Much Too Long for One Line of the Card', voice1: 'Bradley Cooper', requestedBy: null };

export class FakeStage implements GamePlayerHost {
  readonly calls: string[] = [];
  /** The next command is refused with this. */
  refuses: string | null = null;
  displaysOpen = true;
  isSingleScreen = false;
  hasTracks = false;
  picture: string | null = null;
  players: readonly StageSinger[] = [1, 2].map(playerId => ({ playerId, display: 1, voice: null }));
  unconfirmed = false;

  #state: PlaybackState = 'Idle';
  #song: StageSong | null = null;
  #loading: StageSong | null = null;
  #countdown = 0;
  #speedDrop = 0;
  #speed = 1;
  #speedRound = false;
  #hiding: LyricsHiding = 'None';
  #tracks = { vocals: 1, instrumental: 0 };
  #position: StagePosition | null = null;
  #countsFromSec = 0;
  #revision = 0;
  #view: GamePlayerView;
  readonly #now: () => number;
  readonly #listeners = new Set<(view: GamePlayerView) => void>();
  readonly #levels = new Set<(levels: Levels) => void>();
  /** The DJ's faders are the desk's. */
  readonly #desk: Pick<GamePlayerHost, 'setVolume' | 'setMixGain' | 'setMixMuted'>;

  constructor(now: () => number, desk: Pick<GamePlayerHost, 'setVolume' | 'setMixGain' | 'setMixMuted'>) {
    this.#now = now;
    this.#desk = desk;
    this.#view = this.#make();
  }

  get view(): GamePlayerView {
    return this.#view;
  }

  onView(listener: (view: GamePlayerView) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  onLevels = (listener: (levels: Levels) => void) => {
    this.#levels.add(listener);
    return () => void this.#levels.delete(listener);
  };

  nowSec = (): number => this.#now() / 1000;

  // ──── What happens by itself ────

  load(song: StageSong): void {
    this.#loading = song;
    this.#song = null;
    this.#go('Idle');
  }

  loaded(): void {
    this.#song = this.#loading;
    this.#loading = null;
    this.#speed = this.#speedRound ? 0.75 : 1;
    this.#go('Loaded');
  }

  dropSpeed(): void {
    this.#speedDrop = 3;
    this.#countsFromSec = this.nowSec();
    this.tell();
  }

  /** Time goes by. */
  tick(): void {
    const left = 3 - Math.floor(this.nowSec() - this.#countsFromSec);
    if (this.#state === 'Countdown' && left !== this.#countdown) {
      this.#countdown = Math.max(0, left);
      if (left > 0) return this.tell();
      this.#position = this.#at(0, true);
      return this.#go('Playing');
    }
    if (this.#speedDrop > 0 && left !== this.#speedDrop) {
      this.#speedDrop = Math.max(0, left);
      if (left <= 0) this.#setSpeed(0.75);
      this.tell();
    }
    if (this.#state === 'Playing' && this.#clock() >= LENGTH_SEC) this.#go('Score');
    // The pill "Skip to lyrics" comes and goes
    if (this.#view.canSkipToLyrics !== this.#canSkipToLyrics()) this.tell();
  }

  hear(mics: readonly Meter[]): void {
    const song = this.#state === 'Playing' ? 0.35 + 0.25 * Math.sin(this.#clock() * 7) * Math.sin(this.#clock() * 1.3) : 0;
    for (const listener of this.#levels) listener({ song, mics });
  }

  // ──── Commands ────

  home = () => this.#do('home', () => this.#go('Loaded'));
  getReady = () => this.#do('getReady', () => this.#go('Preview'));

  play = () => this.#do('play', () => {
    this.#countdown = 3;
    this.#countsFromSec = this.nowSec();
    this.#go('Countdown');
  });

  pause = () => this.#do('pause', () => {
    this.#position = this.#at(this.#clock(), false);
    this.#go('Paused');
  });

  resume = () => this.#do('resume', () => {
    this.#position = this.#at(this.#clock(), true);
    this.#go('Playing');
  });

  stop = () => this.#do('stop', () => this.#go('Score'));

  cancelLoad = () => this.#do('cancelLoad', () => {
    this.#loading = null;
    this.#go('Idle');
  });

  skipTo = (clockSec: number) => this.#do(`skipTo ${clockSec.toFixed(0)}`, () => {
    this.#position = this.#at(Math.max(this.#clock(), clockSec), this.#state === 'Playing');
    this.tell();
  });

  skipForward = () => this.skipTo(this.#clock() + 10);
  skipToLyrics = () => this.skipTo(FIRST_LYRICS_SEC - 2);

  setSpeed = (speed: number) => this.#do(`setSpeed ${speed}`, () => {
    this.#setSpeed(speed);
    this.tell();
  });

  setSpeedRound = (on: boolean) => this.#do(`setSpeedRound ${on}`, () => {
    this.#speedRound = on;
    this.#setSpeed(on ? 0.75 : 1);
    this.tell();
  });

  setLyricsHiding = (hiding: LyricsHiding) => this.#do(`setLyricsHiding ${hiding}`, () => {
    this.#hiding = hiding;
    this.tell();
  });

  setTrackGains = (vocals: number, instrumental: number) => this.#do(`setTrackGains ${vocals} ${instrumental}`, () => {
    this.#tracks = { vocals, instrumental };
    this.tell();
  });

  setFavourite = (isFavourite: boolean) => this.#do(`setFavourite ${isFavourite}`, () => this.#mark({ isFavourite }));
  setBroken = (isBroken: boolean) => this.#do(`setBroken ${isBroken}`, () => this.#mark({ isBroken }));
  setVolume = (gain: number) => this.#do(`setVolume ${gain}`, () => this.#desk.setVolume(gain));
  setMixGain = (id: number, gain: number) => this.#desk.setMixGain(id, gain);
  setMixMuted = (id: number, muted: boolean) => this.#desk.setMixMuted(id, muted);

  // ──── The view ────

  tell(): void {
    this.#view = this.#make();
    for (const listener of this.#listeners) listener(this.#view);
  }

  async #do(call: string, change: () => void | Promise<void>): Promise<void> {
    this.calls.push(call);
    const { refuses } = this;
    this.refuses = null;
    if (refuses) throw new Error(refuses);
    await change();
  }

  #go(state: PlaybackState): void {
    this.#state = state;
    if (state !== 'Countdown') this.#countdown = 0;
    if (state !== 'Playing' && state !== 'Paused') [this.#position, this.#speedDrop] = [null, 0];
    this.tell();
  }

  #mark(change: Partial<StageSong>): void {
    this.#song = { ...this.#song!, ...change };
    this.tell();
  }

  #setSpeed(speed: number): void {
    const { running } = this.#position ?? { running: false };
    if (this.#position) this.#position = this.#at(this.#clock(), running);
    this.#speed = speed;
  }

  #at(clockSec: number, running: boolean): StagePosition {
    return { atCoreSec: this.nowSec(), clockSec, running, timeline: { startSec: 0, endSec: LENGTH_SEC } };
  }

  #clock(): number {
    if (!this.#position) return 0;
    const { atCoreSec, clockSec, running } = this.#position;
    return running ? clockSec + (this.nowSec() - atCoreSec) * this.#speed : clockSec;
  }

  #canSkipToLyrics(): boolean {
    return ['Playing', 'Paused'].includes(this.#state) && this.#clock() < FIRST_LYRICS_SEC - 5;
  }

  #make(): GamePlayerView {
    const state = this.#state;
    const open = this.displaysOpen || this.isSingleScreen;
    const isRunning = state === 'Countdown' || state === 'Playing' || state === 'Paused';
    const isDuet = this.#song?.voice1 != null;
    return {
      revision: ++this.#revision, state, song: this.#song, loading: this.#loading, busy: false,
      anyDisplayOpen: open, isSingleScreen: this.isSingleScreen,
      playButton: state === 'Playing' ? 'Pause' : state === 'Paused' ? 'Resume' : 'Play',
      canPlay: state === 'Playing' || state === 'Paused' || (open && ['Loaded', 'Preview', 'Score'].includes(state)),
      canGetReady: open && (state === 'Loaded' || state === 'Score'),
      canHome: state === 'Preview' || state === 'Score',
      canStop: isRunning,
      canSkip: state === 'Playing' || state === 'Paused',
      canSkipToLyrics: this.#canSkipToLyrics(),
      countdown: this.#countdown, speedDrop: this.#speedDrop, position: this.#position,
      speed: this.#speed, speedRound: this.#speedRound, lyricsHiding: this.#hiding,
      picture: this.#song ? this.picture : null, showsVideo: false,
      tracks: this.#song && this.hasTracks ? this.#tracks : null,
      singers: open ? this.players.map((one, i) => ({ ...one, voice: isDuet ? ([0, 1, -1] as const)[i % 3]! : null })) : [],
      duet: isDuet ? { canAssign: !isRunning && this.players.length > 1, unconfirmed: this.unconfirmed } : null,
    };
  }
}
