/**
 * One open song: everything the editor does, without a framework. The page gives it events and draws what it says.
 *
 * `stage` changes with every movement of the pointer and is for the canvas; `state` is for everything else and changes only
 * when a command is done.
 */
import { isNote, parseHiddenTools, toggledTools } from '@uk/chart';
import type { EditorToolId } from '@uk/chart';
import {
  applyChartText, aroundSelection, beatAt, bpmConcern, change, clearSelection, dismissDoubts, doubtKey, endTyping,
  findNotes, flagsJson, isEditable, keyName, lineAt, lookUpKey, loopMs, lyricOf, markLocalSaved, markSaved, msAt,
  multipliedBpm, namesOf, nextLyric, nextMatch, nextPlace, nextProblem, openChart, primaryNote, runKey, saveRequest,
  scrollRange, secondsOf, selectAll, selectNote, setBpm, setDoubts, setLyric, setSessionNotes, setSong,
  setSongDuration, setText, setWordEnd, tap, tappedBpm, togglePick, unsaved,
} from '@uk/editor-model';
import type { EditTool, EditorState, KeyCommand, KeyPlace, KeyPress, PickMode, Song, WhoseNotes } from '@uk/editor-model';
import {
  WAVEFORM, ZOOM, arrange, arrangedFor, barBeat, barPartAt, barWindow, beatToX, cancelGesture, centerOn, changeEditor,
  createStage, createViewport, doubleClick, dragBar, follow, insideSong, isWhole, keyContext, lyricAt, middleBeat,
  openMenu, pitchToY, playheadBeat, pointerDown, pointerLeave, pointerMove, pointerUp, scrollBy, scrollTo,
  scrollToBar, settle, showBeat, showPlayhead, showSelection, showSpan, showWhole, sliderOf, stepOf, wheel,
  wholeZoom, zoomOfSlider, zoomTo,
} from '@uk/editor-view';
import type {
  Arranged, BarPart, MenuTarget, Peaks, Playback, Point, Press, Reaction, Scene, Stage, Theme, Viewport, WheelTurn,
} from '@uk/editor-view';
import { doubtsOfSong } from '@uk/engine-client';
import type { EditorData, LyricsMatch, TagsAndDraft } from '@uk/engine-client';
import type { Addresses, EditorSound, MixSource, Source } from './audio.ts';
import { STOPPED, ask, exactMs, giveUp, heard, isMoving, momentAt, settled } from './clock.ts';
import type { Clock } from './clock.ts';
import { errorText } from './desk.ts';
import type { Desk } from './desk.ts';
import { Downloads } from './downloads.ts';
import { askingFirst } from './engine.ts';
import type { EditorEngine } from './engine.ts';
import { RegenerateTool, VibratoTool } from './generate.ts';
import type { Regenerate, Vibrato } from './generate.ts';
import { settingKeys } from './host.ts';
import type { EditorHost, SettingsStore } from './host.ts';
import { languageCodes } from './languages.ts';
import { menuFor, menuOfSelected } from './menus.ts';
import type { Menu, MenuAction } from './menus.ts';
import { MicrophoneUse } from './microphone.ts';
import { noticeText } from './notices.ts';
import { readPanels } from './panels.ts';
import type { InspectorTab, Panels } from './panels.ts';
import { SILENT, makePlan } from './plan.ts';
import { RecordTool } from './record.ts';
import type { RecordState } from './record.ts';
import { SongTool, readBackupRule } from './song.ts';
import type { SongParts } from './song.ts';
import type { Message, TextKey } from './texts.ts';
import { belowVocals, isHeard, musicHeight, musicSource, playedFor, tracksFor } from './tracks.ts';
import type { TrackName, TrackSwitches, Tracks, VocalSource } from './tracks.ts';
import { EditedVocals } from './vocals.ts';
import { chooseSource, readView } from './view-settings.ts';
import type { ViewSettings } from './view-settings.ts';
import { FIRST_VOICES, VoicesTool, readVoices } from './voices.ts';
import type { VoiceSettings, VoicesState } from './voices.ts';

export interface SessionOptions {
  /** The engine's id of the song. */
  readonly id: string;
  readonly engine: EditorEngine;
  readonly audio: EditorSound;
  readonly host: Pick<EditorHost, 'settings' | 'knownTags'>;
  /** The clock of the audio's messages. */
  readonly now?: () => number;
}

/** A window over the editor: it has the keyboard. */
export type WindowName = 'text' | 'notes' | 'selectAll' | 'fixSpaces' | 'help' | 'layout' | 'notSaved' | 'tap' | 'lowBpm'
  | 'duet' | 'tags' | 'backups' | 'files' | 'usdb';

export interface OpenMenu {
  readonly target: MenuTarget;
  /** On the canvas. */
  readonly at: Point;
  /** The syllable's field has the keyboard. */
  readonly typing: boolean;
}

export interface Find {
  readonly query: string;
  readonly index: number;
  /** Counts how often it was asked for, so the field gets the keyboard again. */
  readonly asked: number;
}

/** The field on a note, with what is typed so far. The chart gets it when the field closes or goes on. */
export interface Writing {
  readonly id: number;
  readonly text: string;
}

type Sound = Omit<ViewSettings, 'playheadMs' | 'middleBeat' | 'source'>;

export interface SessionState extends Sound, SongParts, VoicesState {
  /** Without what is being dragged right now. */
  readonly editor: EditorState;
  readonly playing: boolean;
  /** Times the song's speed, below 0 backwards, while J or L winds it; else 0. Nothing is edited meanwhile. */
  readonly shuttle: number;
  readonly panels: Panels;
  readonly inspectorTab: InspectorTab;
  readonly sound: 'loading' | 'ready' | 'failed';
  readonly has: ReadonlySet<Source>;
  /** What is heard of the song, or was before its tracks were silenced or only the music played. */
  readonly source: Source;
  /** The engine's music without the voice is there. Known once the sound is loaded. */
  readonly hasMusic: boolean;
  readonly tracks: Tracks;
  /** What the vocals' track shows and plays. */
  readonly vocalSource: VocalSource;
  /** Everything, whatever the tracks say. */
  readonly muted: boolean;
  readonly hidden: ReadonlySet<EditorToolId>;
  readonly window: WindowName | null;
  readonly menu: OpenMenu | null;
  readonly writing: Writing | null;
  readonly tool: EditTool;
  readonly snapping: boolean;
  readonly find: Find | null;
  /** What was chosen last for "select all" in a duet. */
  readonly whose: WhoseNotes;
  /** When the beat was tapped, in ms. */
  readonly taps: readonly number[];
  /** A very low BPM the user should confirm, and the window to go back to. */
  readonly lowBpm: { readonly bpm: number; readonly from: WindowName | null } | null;
  /** The panels over the roll: one at a time. */
  readonly downbeatPanel: boolean;
  readonly regenerate: Regenerate | null;
  readonly vibrato: Vibrato | null;
  readonly record: RecordState | null;
  readonly saving: 'saved' | 'unsaved' | 'saving' | 'failed';
  readonly toast: { readonly id: number; readonly message: Message } | null;
  /** Whose lyrics LRCLIB had for the song; null: they aren't from there. */
  readonly lyrics: LyricsMatch | null;
}

/** Where the keyboard is. `find`, `menuText`, `lyric`: in their fields. */
export type Focus = 'page' | 'text' | 'slider' | 'button' | 'find' | 'menuText' | 'lyric';

export interface KeyDown extends KeyPress {
  readonly repeat: boolean;
  readonly isComposing: boolean;
  readonly keyCode: number;
  readonly timeStamp: number;
}

const SAVE_AFTER_MS = 800;
const TRY_AGAIN_MS = 10_000;
const CLOSE_WITHIN_MS = 2000;
/** WebKitGTK can deliver one press of Space twice. */
const ONE_PRESS_MS = 150;
/** J and L, faster with every press. */
const FASTEST_SHUTTLE = 8;
/** One press of Ctrl and + or −. */
const ZOOM_STEP = 1.4;
/** Nobody taps faster. */
const ONE_TAP_MS = 80;
/** Loudness of the tones and the clicks beside the song's. */
const LOUDNESS = { tones: 0.25, clicks: 0.3 } as const;
const LONGEST_PITCH_MS = 2000;

/** Commands that go on while the key is held; the others once for each press. */
const REPEATS: ReadonlySet<KeyCommand['do']> = new Set([
  'move', 'step', 'shiftPitch', 'resize', 'moveBoundary', 'nudgeFlag', 'nudgeBreak', 'nudgeCleanup', 'selectNext', 'extendSelection',
  'seek', 'zoomIn', 'zoomOut', 'goToPlace', 'undo', 'redo', 'nextMatch', 'goToLyric',
]);

const readKeys = (json: string | null): Set<string> => {
  try {
    const keys: unknown = JSON.parse(json || '[]');
    return new Set(Array.isArray(keys) ? keys.filter(key => typeof key === 'string') : []);
  } catch {
    return new Set();
  }
};

/** Loads the song. Fails if the engine can't give it; sound that can't be loaded is told and leaves the rest working. */
export async function openSession(options: SessionOptions): Promise<Session> {
  const downloads = new Downloads(options.engine);
  const engine = askingFirst(options.engine, downloads);
  const { id, host: { settings } } = options;
  const read = (key: string) => settings.read(key).catch(() => null);
  const snapping = read(settingKeys.snapping);
  const [data, flags, sessionNotes, view, hidden, backups, voices, panels] = await Promise.all([
    engine.getEditorData(id), read(settingKeys.flags(id)), read(settingKeys.notes(id)), read(settingKeys.view(id)), read(settingKeys.hiddenTools),
    read(settingKeys.backups), read(settingKeys.voices), read(settingKeys.panels),
  ]);
  return new Session({ ...options, engine, downloads }, data, openChart(data, { flags, sessionNotes }), {
    view: readView(view), hidden: parseHiddenTools(hidden), backupRule: readBackupRule(backups), voices: readVoices(voices), panels: readPanels(panels),
    snapping: await snapping !== 'off',
  });
}

export class Session {
  stage: Stage;
  state: SessionState;
  playback: Playback;
  /** The waveform of the vocals, or of the song where they aren't separate; null while it isn't there. */
  peaks: Peaks | null = null;
  musicPeaks: Peaks | null = null;
  readonly regenerate: RegenerateTool;
  readonly vibrato: VibratoTool;
  readonly microphone: MicrophoneUse;
  readonly voices: VoicesTool;
  readonly record: RecordTool;
  readonly song: SongTool;
  /** Asks before the engine downloads something for one of the tools. */
  readonly downloads: Downloads;

  readonly #id: string;
  readonly #engine: EditorEngine;
  readonly #audio: EditorSound;
  readonly #settings: SettingsStore;
  readonly #now: () => number;
  #vocals: EditedVocals;

  readonly #stateListeners = new Set<() => void>();
  readonly #stageListeners = new Set<() => void>();
  readonly #endMessages: () => void;

  #clock: Clock = STOPPED;
  #arranged: Arranged;
  /** The scroll position to start with, until the canvas has its size. */
  #startAt: ViewSettings | null;
  #sentPlan: readonly unknown[] = [];
  #planIsSilent = true;
  #sentLoop = '';
  #sentMix: { readonly source: MixSource; readonly song: number } | null = null;
  #allPeaks = new Map<MixSource, Promise<Peaks>>();
  /** The waveform's height before its track was folded. */
  #openWaveform: number = WAVEFORM.start;
  readonly #soundLoaded: Promise<void>;
  #soundWritten: Promise<void> = Promise.resolve();
  #lastSpace = -Infinity;
  /** While "/" plays what is around the selection: where it ends, and where the playhead goes back to. */
  #around: { readonly endMs: number; readonly backMs: number } | null = null;
  /** The strip with the whole song is being dragged: how the view was before. */
  #stripDrag: { readonly part: Exclude<BarPart, 'outside'>; readonly x: number; readonly width: number; readonly before: Viewport } | null = null;
  /** What was on the screen before the whole song, and where the playhead was then. */
  #beforeWhole: { readonly zoom: number; readonly scrollX: number; readonly playheadMs: number } | null = null;
  /** Where J or L began to wind at this speed. */
  #shuttleFrom = { ms: 0, atMs: 0 };
  #saveTimer: ReturnType<typeof setTimeout> | undefined;
  #saving: Promise<boolean> | null = null;
  #closed = false;
  #doubtsRun = 0;
  #settledDoubts = new Set<string>();

  constructor(
    { id, engine, downloads, audio, host, now = () => performance.now() }: SessionOptions & { readonly downloads: Downloads }, data: EditorData, editor: EditorState,
    { view, hidden, backupRule, voices, panels, snapping }: {
      view: ViewSettings; hidden: ReadonlySet<EditorToolId>; backupRule: SongParts['backupRule']; voices: VoiceSettings; panels: Panels; snapping: boolean;
    },
  ) {
    this.#id = id;
    this.#engine = engine;
    this.downloads = downloads;
    this.#audio = audio;
    this.#settings = host.settings;
    this.#now = now;
    this.#vocals = new EditedVocals(id, engine, data, editor.chart.cleanup);
    const has = new Set(this.#vocals.sources().keys());

    this.stage = { ...createStage(editor, createViewport(editor, 800, 400, { zoom: view.zoom, waveform: view.waveform })), snapping };
    this.#arranged = arrange(editor);
    this.#startAt = view;
    const playheadMs = insideSong(editor, view.playheadMs ?? editor.chart.gapMs);
    this.playback = { playheadMs, playing: false, metronome: view.metronome };
    this.#clock = ask(STOPPED, Infinity, { playing: false, positionMs: playheadMs });
    const { zoom, waveform, musicShown, follow: followMode, volume, speed, tones, onlyActiveTones, metronome } = view;
    const source = chooseSource(view.source, has);
    this.state = {
      editor, playing: false, shuttle: 0, panels, inspectorTab: 'note', sound: 'loading', has, source, muted: false, hidden,
      hasMusic: false, tracks: tracksFor(source), vocalSource: source === 'edited' || (source === 'original' && has.has('edited')) ? 'edited' : 'vocals', musicShown,
      zoom, waveform, follow: followMode, volume, speed, tones, onlyActiveTones, metronome,
      window: null, taps: [], lowBpm: null, downbeatPanel: false, regenerate: null, vibrato: null, record: null, menu: null, find: null,
      writing: null, tool: 'select', snapping,
      whose: { active: true, other: false, linked: false }, saving: 'saved', toast: null, lyrics: null,
      backups: null, backupRule, files: null, knownTags: [], offered: [], chosen: null, busy: false, ...FIRST_VOICES, ...voices,
    };
    if (waveform) this.#openWaveform = waveform;
    this.stage = { ...this.stage, view: { ...this.stage.view, below: belowVocals(this.state, this.state) } };
    this.#endMessages = audio.onMessage(message => {
      const jumped = message.jump !== this.#clock.message?.jump;
      this.#clock = heard(this.#clock, message);
      if (jumped) this.#stageChanged();
      // Also while nothing is drawn
      else if (this.#around) this.frame();
    });
    const desk: Desk = {
      id, engine, host, state: () => this.state, set: changes => this.#set(changes), tell: (key, ...args) => this.tell(key, ...args),
      change: (edit, options) => this.change(edit, options), seek: ms => this.seek(ms), hear: source => void this.#hear(source),
      makeRoom: () => this.#makeRoom(), keepTake: take => this.#vocals.keep(take), save: () => this.save(), reload: () => this.reload({ sound: false }),
      setStatus: changes => this.setStatus(changes), closed: () => this.#closed,
    };
    this.regenerate = new RegenerateTool(desk);
    this.vibrato = new VibratoTool(desk);
    this.song = new SongTool(desk, now);
    this.microphone = new MicrophoneUse(desk, audio, now);
    this.voices = new VoicesTool(desk, audio, this.microphone, () => this.#stageChanged());
    this.record = new RecordTool(desk, audio, this.microphone, this.regenerate);
    this.#soundLoaded = this.#loadSound();
    void this.song.lookUpUsdb();
    void this.#lookUpDoubts();
  }

  // ──── Telling ────

  /** Returns the function that ends it. */
  onState(listener: () => void): () => void {
    this.#stateListeners.add(listener);
    return () => this.#stateListeners.delete(listener);
  }

  /** The canvas has to be drawn again. */
  onStage(listener: () => void): () => void {
    this.#stageListeners.add(listener);
    return () => this.#stageListeners.delete(listener);
  }

  #set(changes: Partial<SessionState>): void {
    const changed = Object.entries(changes).some(([key, value]) => this.state[key as keyof SessionState] !== value);
    if (!changed) return;
    // What opens over the roll or listens needs the sound, or the keys that would stop it
    if (this.state.shuttle && (changes.window || changes.menu || changes.writing || changes.record || changes.regenerate || changes.vibrato)) this.#endShuttle();
    this.state = { ...this.state, ...changes };
    for (const listener of this.#stateListeners) listener();
  }

  #stageChanged(): void {
    for (const listener of this.#stageListeners) listener();
  }

  tell(key: TextKey, ...args: NonNullable<Message['args']>): void {
    this.#tell({ key, args });
  }

  #tell(message: Message): void {
    this.#set({ toast: { id: (this.state.toast?.id ?? 0) + 1, message } });
  }

  dismissToast(id: number): void {
    if (this.state.toast?.id === id) this.#set({ toast: null });
  }

  // ──── The chart ────

  /** A command of the model. `show`: what is selected stays on the screen; `end`: which end of it moved. */
  change(edit: (editor: EditorState) => EditorState, { show = false, end }: { show?: boolean; end?: 'left' | 'right' | undefined } = {}): void {
    const { editor: before, view } = this.stage;
    const editor = edit(before);
    if (editor === before) return;
    let next = settle(view, before, editor);
    if (show) next = showSelection(next, editor, end);
    // Beat 0 comes near the left edge: that is where it is picked
    if (editor.pickMode === 'gap' && before.pickMode !== 'gap') next = scrollTo(next, -next.width * 0.3, scrollRange(editor));
    this.#put({ ...this.stage, editor, view: next });
  }

  #put(stage: Stage): void {
    const before = this.stage;
    if (stage === before) return;
    this.stage = stage;
    if (!stage.gesture?.moved) this.#chartChanged();
    if (stage.view.zoom !== this.state.zoom) this.#set({ zoom: stage.view.zoom });
    this.#sendLoop();
    this.#stageChanged();
  }

  #chartChanged(): void {
    const { editor } = this.stage;
    const { notice } = this.state.editor;
    if (editor === this.state.editor) return;
    this.#set({ editor });
    if (editor.notice && editor.notice !== notice) this.#tell(noticeText(editor.notice, namesOf(editor)));
    const left = unsaved(editor);
    if (left.chart || left.local) this.#scheduleSave(SAVE_AFTER_MS);
    if (left.chart && this.state.saving === 'saved') this.#set({ saving: 'unsaved' });
    this.#sendPlan();
    this.record.check();
  }

  // ──── The pointer ────

  readonly pointer = {
    down: (press: Press): void => {
      this.#endShuttle();
      this.closeMenu();
      this.#react(pointerDown(this.stage, this.playback, press, this.voices.trace()));
    },
    move: (press: Press): void => this.#react(pointerMove(this.stage, press)),
    up: (press: Press): void => this.#react(pointerUp(this.stage, press)),
    cancel: (): void => this.#react(cancelGesture(this.stage)),
    leave: (): void => this.#put(pointerLeave(this.stage)),
    twice: (press: Press): void => {
      const id = press.mod || this.stage.gesture ? null : lyricAt(this.stage, this.playback, press);
      if (id === null) this.#put(doubleClick(this.stage, this.playback, press));
      else this.writeLyric(id);
    },
    menu: (press: Press): void => {
      this.closeMenu();
      this.#react(openMenu(this.stage, this.playback, press, this.voices.trace()));
    },
    wheel: (turn: WheelTurn): void => {
      // The field on a note goes along
      if (this.state.menu) this.closeMenu();
      this.#put(wheel(this.stage, turn));
    },
  };

  #react({ stage, effects }: Reaction): void {
    this.#put(stage);
    for (const effect of effects) {
      switch (effect.do) {
        case 'seek': this.seek(effect.ms, { scroll: false }); break;
        case 'scrub': this.#scrub(effect.ms); break;
        case 'scrubEnd': this.#scrub(null); break;
        case 'tone': this.#sendTone(effect.pitch); break;
        case 'toneEnd': this.#sendTone(null); break;
        case 'openMenu': this.#set({ menu: { target: effect.target, at: effect.at, typing: false } }); break;
      }
    }
  }

  // ──── The view ────

  resize(width: number, height: number, sizes = this.stage.view.sizes): void {
    const { view, editor } = this.stage;
    if (width === view.width && height === view.height && sizes === view.sizes && !this.#startAt) return;
    const range = scrollRange(editor);
    const resized: Viewport = { ...view, width, height, sizes };
    const least = wholeZoom(resized, range);
    let next = view.zoom < least || (!this.#startAt && isWhole(view, range)) ? { ...resized, zoom: least } : resized;
    if (this.#startAt) {
      const { middleBeat: middle } = this.#startAt;
      next = middle === null ? scrollTo(next, playheadBeat(this.stage, this.playback) * next.zoom - width * 0.1, range) : centerOn(next, middle, range);
      this.#startAt = null;
    } else {
      next = scrollBy(next, 0, range);
    }
    this.#put({ ...this.stage, view: next });
  }

  #setView(view: Viewport): void {
    if (view !== this.stage.view) this.#put({ ...this.stage, view });
  }

  zoomTo(zoom: number): void {
    this.#setView(zoomTo(this.stage.view, zoom, scrollRange(this.stage.editor)));
    this.#storeView();
  }

  /** 0: hidden. */
  setWaveform(waveform: number): void {
    if (waveform) this.#openWaveform = waveform;
    this.#set({ waveform });
    this.#layOut();
    this.#storeView();
  }

  /** Folds a track of the sound, or opens it again as high as it was. */
  foldTrack(name: TrackName): void {
    if (name === 'vocals') return this.setWaveform(this.state.waveform ? 0 : this.#openWaveform);
    this.#set({ musicShown: !this.state.musicShown });
    this.#layOut();
    this.#storeView();
  }

  /** The heights of the tracks under the notes. */
  #layOut(): void {
    const { waveform } = this.state;
    const { view } = this.stage;
    const below = belowVocals(this.state, this.state);
    if (waveform !== view.waveform || below !== view.below) this.#setView({ ...view, waveform, below });
  }

  /** The zoom slider, 0 to 1. */
  get zoomPlace(): number {
    return sliderOf(this.stage.view, scrollRange(this.stage.editor));
  }

  setZoomPlace(place: number): void {
    this.#zoomAround(zoomOfSlider(this.stage.view, place, scrollRange(this.stage.editor)));
  }

  /** The playhead stays where it is on the screen, or the middle if it isn't there. */
  #zoomAround(zoom: number): void {
    const { view, editor } = this.stage;
    const x = beatToX(view, playheadBeat(this.stage, this.playback));
    this.#setView(zoomTo(view, zoom, scrollRange(editor), x >= 0 && x <= view.width ? x : undefined));
    this.#storeView();
  }

  get seesWhole(): boolean {
    return isWhole(this.stage.view, scrollRange(this.stage.editor));
  }

  /** The whole song on the screen; again: back to what was there, or to where the playhead was put meanwhile. */
  zoomWhole(): void {
    const { view, editor } = this.stage;
    const range = scrollRange(editor);
    const { playheadMs } = this.playback;
    if (!this.seesWhole) {
      this.#beforeWhole = { zoom: view.zoom, scrollX: view.scrollX, playheadMs };
      this.#setView(showWhole(view, range));
    } else if (this.#beforeWhole) {
      const { zoom, scrollX, playheadMs: before } = this.#beforeWhole;
      const back = scrollTo({ ...view, zoom: Math.max(zoom, wholeZoom(view, range)) }, scrollX, range);
      this.#beforeWhole = null;
      this.#setView(before === playheadMs ? back : showPlayhead(back, playheadBeat(this.stage, this.playback), range));
    }
    this.#storeView();
  }

  /** What "this line" and "close up" are about: the selected note, or the playhead, and the playhead while the song plays. */
  #placeToSee(): number {
    const note = this.state.playing ? null : primaryNote(this.stage.editor);
    return note ? note.startBeat : playheadBeat(this.stage, this.playback);
  }

  zoomToLine(): void {
    const { view, editor } = this.stage;
    const line = lineAt(editor, this.#placeToSee());
    if (line) this.#setView(showSpan(view, line, scrollRange(editor)));
    this.#storeView();
  }

  zoomClose(): void {
    const { view, editor } = this.stage;
    const range = scrollRange(editor);
    this.#setView(centerOn(zoomTo(view, ZOOM.close, range), this.#placeToSee(), range));
    this.#storeView();
  }

  /** The strip with the whole song; `x` and `width` in its pixels. */
  readonly strip = {
    partAt: (x: number, width: number): BarPart => barPartAt(barWindow(this.stage.view, scrollRange(this.stage.editor), width), x),
    /** Beside the window the view and the playhead go there, and the window can be dragged on. */
    down: (x: number, width: number): void => {
      this.closeMenu();
      const { editor } = this.stage;
      const range = scrollRange(editor);
      let part = this.strip.partAt(x, width);
      if (part === 'outside') {
        this.seek(msAt(editor, barBeat(x / width, range)), { scroll: false });
        this.#setView(scrollToBar(this.stage.view, x / width, range));
        part = 'window';
      }
      this.#stripDrag = { part, x, width, before: this.stage.view };
    },
    move: (x: number): void => {
      const drag = this.#stripDrag;
      if (drag) this.#setView(dragBar(drag.before, drag.part, (x - drag.x) / drag.width, scrollRange(this.stage.editor)));
    },
    up: (): void => {
      if (!this.#stripDrag) return;
      this.#stripDrag = null;
      this.#storeView();
    },
    /** As before the drag. */
    cancel: (): void => {
      if (this.#stripDrag) this.#setView(this.#stripDrag.before);
      this.#stripDrag = null;
    },
    dragged: (): BarPart | null => this.#stripDrag?.part ?? null,
    /** With the keys: the window by a tenth of what is seen, or by all of it. */
    scroll: (screens: number): void => {
      const { view, editor } = this.stage;
      this.#setView(scrollBy(view, screens * view.width, scrollRange(editor)));
      this.#storeView();
    },
  };

  toggleFollow(): void {
    this.#set({ follow: this.state.follow === 'page' ? 'steady' : 'page' });
    this.#storeView();
  }

  /** Opens or closes what is beside the roll. */
  togglePanel(name: keyof Panels): void {
    const panels = { ...this.state.panels, [name]: !this.state.panels[name] };
    this.#set({ panels });
    this.#settings.write(settingKeys.panels, JSON.stringify(panels)).catch(() => {});
  }

  openInspector(tab: InspectorTab): void {
    this.#set({ inspectorTab: tab });
    if (!this.state.panels.inspector) this.togglePanel('inspector');
  }

  /** Before each drawing: where the playhead is now, and the view along with it. */
  frame(): void {
    const now = this.#now();
    if (this.state.shuttle) this.#wind(now);
    this.#clock = settled(this.#clock, now);
    const { playing, playheadMs } = momentAt(this.#clock, now);
    this.playback = { playing, playheadMs, metronome: this.state.metronome };
    if (playing !== this.state.playing) {
      this.#set({ playing });
      if (!playing) this.#storeView();
    }
    if (this.#around && (!playing || playheadMs >= this.#around.endMs)) return this.#comeBack();
    if (!(playing || this.state.shuttle) || this.stage.gesture || this.#stripDrag) return;
    const { view, editor } = this.stage;
    const followed = follow(view, playheadBeat(this.stage, this.playback), this.state.follow, scrollRange(editor), editor.loop);
    if (followed !== view) this.stage = { ...this.stage, view: followed };
  }

  /** Whether the next frame will look different without anything else happening. */
  get moving(): boolean {
    return this.state.sound === 'ready' && isMoving(this.#clock, this.#now());
  }

  scene(theme: Theme): Scene {
    const { editor } = this.stage;
    if (!arrangedFor(this.#arranged, editor)) this.#arranged = arrange(editor);
    const matches = this.matches();
    return {
      ...this.stage, ...this.playback, theme, arranged: this.#arranged, peaks: this.peaks, edited: this.state.has.has('vocals') && this.state.vocalSource === 'edited',
      music: musicSource(this.state) && { height: musicHeight(this.state.musicShown), peaks: this.state.musicShown ? this.musicPeaks : null },
      ...this.voices.scene(), recording: this.state.record && { id: this.state.record.id, running: this.record.recording },
      found: matches.length ? { ids: new Set(matches), current: matches[this.state.find!.index] ?? null } : null,
    };
  }

  /** While a passage is recorded: ms of the song until it begins, 0 once it has. */
  get leadInMs(): number {
    const { record } = this.state;
    return record ? Math.max(0, record.passage.startMs - exactMs(this.#clock, this.#now())) : 0;
  }

  // ──── Sound ────

  /** What was asked of the core and refused is told. */
  #send(answer: Promise<unknown>): void {
    if (this.state.sound !== 'ready') return void answer.catch(() => {});
    answer.catch(error => {
      if (this.#closed) return;
      this.#clock = giveUp(this.#clock);
      this.tell('editor.sound_failed', errorText(error));
      this.#stageChanged();
    });
  }

  #address(source: Source): string | null {
    const type = this.#vocals.sources().get(source);
    return type ? this.#engine.getAudioUrl(this.#id, type) : null;
  }

  #musicAddress(has: ReadonlySet<Source> = this.state.has): { instrumental?: string } {
    return has.has('vocals') ? { instrumental: this.#engine.getAudioUrl(this.#id, 'instrumental') } : {};
  }

  async #loadSound(): Promise<void> {
    if (!this.state.has.size) return this.#set({ sound: 'failed' });
    try {
      const addresses = Object.fromEntries([...this.state.has].map(source => [source, this.#address(source)!])) as Addresses;
      // The engine doesn't say whether it has the music alone: one that can't be read does no harm
      const { durationMs } = await this.#audio.open({ sessionId: this.#id, addresses: { ...addresses, ...this.#musicAddress() } });
      if (this.#closed) return;
      if (!this.stage.editor.songDurationSec) this.#late(editor => setSongDuration(editor, durationMs / 1000));
      this.#set({ sound: 'ready' });
      this.#sendMix();
      if (this.state.speed !== 1) this.#send(this.#audio.setSpeed(this.state.speed));
      this.#sendPlan();
      this.#sendLoop();
      this.seek(this.playback.playheadMs, { scroll: false });
      await this.#showPeaks();
      if (!this.#closed) this.voices.sourcesChanged();
      await this.#showMusic();
    } catch (error) {
      if (this.#closed) return;
      this.#set({ sound: 'failed' });
      this.tell('editor.sound_failed', errorText(error));
    }
  }

  /** The engine wrote these sources anew, or they are gone. */
  async #reloadSound(...sources: MixSource[]): Promise<void> {
    await this.#soundLoaded;
    const has = new Set(this.#vocals.sources().keys());
    if (this.#closed) return;
    if (this.state.sound === 'ready') {
      for (const source of sources) {
        this.#allPeaks.delete(source);
        await this.#audio.reload(source, source === 'instrumental' ? this.#musicAddress(has).instrumental ?? null : this.#address(source))
          .catch(error => void (source !== 'instrumental' && this.tell('editor.sound_failed', errorText(error))));
      }
    }
    if (this.#closed) return;
    const { source: before, vocalSource: shown } = this.state;
    const source = has.has(before) ? before : chooseSource(null, has);
    const vocalSource = has.has(shown) ? shown : 'vocals';
    this.#set({ has, source, vocalSource, ...(source !== before && { tracks: tracksFor(source) }) });
    this.#layOut();
    if (source !== before || vocalSource !== shown) this.#sendMix();
    if (vocalSource !== shown || sources.includes(this.#shownAbove())) await this.#showPeaks();
    if (!this.#closed) this.voices.sourcesChanged(...sources.filter(one => one !== 'instrumental'));
    if (sources.includes('instrumental')) await this.#showMusic();
  }

  /** Without a waveform the editor still works. */
  async #showPeaks(): Promise<void> {
    const source = this.#shownAbove();
    const peaks = await this.#peaksOf(source);
    if (this.#closed || this.#shownAbove() !== source) return;
    this.peaks = peaks;
    this.#stageChanged();
  }

  #shownAbove(): Source {
    return this.state.has.has('vocals') ? this.state.vocalSource : 'original';
  }

  async #peaksOf(source: MixSource): Promise<Peaks | null> {
    const loading = this.#allPeaks.get(source) ?? this.#audio.peaks(source);
    this.#allPeaks.set(source, loading);
    const peaks = await loading.catch(() => null);
    if (!peaks) this.#allPeaks.delete(source);
    return peaks;
  }

  /** The music without the voice is there if its waveform is. */
  async #showMusic(): Promise<void> {
    if (this.#closed || !this.state.has.has('vocals')) return;
    const music = await this.#peaksOf('instrumental');
    if (this.#closed) return;
    this.#set({ hasMusic: music !== null });
    // Another chart's sound may not have what was heard
    if (playedFor(this.state.tracks, this.state) === null) this.#set({ tracks: tracksFor(this.state.source) });
    this.#sendMix();
    this.#layOut();
    this.musicPeaks = music ?? (this.state.has.has('original') ? await this.#peaksOf('original') : null);
    if (!this.#closed) this.#stageChanged();
  }

  #sendMix(): void {
    const { volume, muted, tracks } = this.state;
    if (this.state.sound !== 'ready') return;
    const played = playedFor(tracks, this.state) ?? this.state.source;
    const mix = played === 'silence' ? { source: this.state.source, song: 0 } : { source: played, song: muted ? 0 : volume };
    if (mix.source === this.#sentMix?.source && mix.song === this.#sentMix.song) return;
    this.#sentMix = mix;
    this.#send(this.#audio.setMix({ ...mix, ...LOUDNESS }));
  }

  #sendPlan(): void {
    if (this.state.sound !== 'ready') return;
    const { tones, onlyActiveTones: onlyActive } = this.state;
    // Not against the beat that is tapped
    const metronome = this.state.metronome && this.state.window !== 'tap';
    const { editor } = this.stage;
    const wanted = [editor.chart, editor.activeSinger, editor.songDurationSec, tones, onlyActive, metronome];
    if (wanted.every((value, i) => value === this.#sentPlan[i])) return;
    this.#sentPlan = wanted;
    const silent = !tones && !metronome;
    if (silent && this.#planIsSilent) return;
    this.#planIsSilent = silent;
    this.#send(this.#audio.setPlan(silent ? SILENT : makePlan(editor, { tones, onlyActive, metronome })));
  }

  #sendLoop(): void {
    if (this.state.sound !== 'ready') return;
    // "/" plays over the loop's end
    const loop = this.#around ? null : loopMs(this.stage.editor);
    const wanted = loop && loop.endMs > loop.startMs ? loop : null;
    const key = wanted ? `${wanted.startMs} ${wanted.endMs}` : '';
    if (key === this.#sentLoop) return;
    this.#sentLoop = key;
    this.#send(this.#audio.setLoop(wanted));
  }

  togglePlayback(): void {
    const { editor } = this.stage;
    if (this.record.recording) return this.record.stop(true);
    if (this.state.shuttle) return this.#endShuttle();
    this.#endAround();
    if (this.state.playing) {
      this.#clock = ask(this.#clock, this.#now(), { playing: false });
      this.#send(this.#audio.pause());
    } else {
      // The next click sets the grid: it has to stand still
      if (editor.pickMode === 'gap' || editor.pickMode === 'downbeat') return;
      if (this.state.sound !== 'ready') return this.tell(this.state.sound === 'loading' ? 'editor.sound_loading' : 'editor.no_sound');
      this.closeMenu();
      this.change(endTyping);
      const endMs = editor.songDurationSec * 1000;
      if (endMs && this.playback.playheadMs >= endMs - 50) this.seek(0);
      this.#clock = ask(this.#clock, this.#now(), { playing: true, ...(this.#clock.asked?.positionMs != null && { positionMs: this.#clock.asked.positionMs }) });
      this.#send(this.#audio.play());
    }
    this.frame();
    this.#stageChanged();
  }

  /** Plays on from there if it plays already. */
  playFrom(ms: number): void {
    this.seek(ms);
    if (!this.state.playing) this.togglePlayback();
  }

  /** "/": what is selected with a second before and after it, then the playhead is back where it was. Again: once more. */
  playAround(): void {
    const { editor } = this.stage;
    if (editor.pickMode === 'gap' || editor.pickMode === 'downbeat') return;
    if (this.state.sound !== 'ready') return this.togglePlayback();
    const backMs = this.#around?.backMs ?? this.playback.playheadMs;
    const { startMs, endMs } = aroundSelection(editor, beatAt(editor, backMs));
    this.seek(startMs);
    if (!this.state.playing) this.togglePlayback();
    this.#around = { endMs, backMs };
    this.#sendLoop();
  }

  #endAround(): void {
    if (!this.#around) return;
    this.#around = null;
    this.#sendLoop();
  }

  /** What "/" played is over. */
  #comeBack(): void {
    const { backMs } = this.#around!;
    this.#endAround();
    if (this.state.playing) this.togglePlayback();
    this.seek(backMs);
  }

  seek(ms: number, { scroll = true } = {}): void {
    this.#endShuttle();
    this.#endAround();
    const { editor, view } = this.stage;
    const positionMs = insideSong(editor, ms);
    this.#clock = ask(this.#clock, this.#now(), { playing: this.playback.playing, positionMs });
    if (this.state.sound === 'ready') this.#send(this.#audio.seek(positionMs));
    this.frame();
    if (scroll && !this.playback.playing) this.#setView(showPlayhead(view, playheadBeat(this.stage, this.playback), scrollRange(editor)));
    this.#stageChanged();
  }

  /** To where the next or the previous note of the active singer begins. */
  seekNote(direction: 1 | -1): void {
    const { editor } = this.stage;
    const here = playheadBeat(this.stage, this.playback);
    const starts = editor.chart.notes.filter(isNote).filter(note => isEditable(editor, note)).map(note => note.startBeat)
      .filter(beat => (beat - here) * direction > 0.01);
    if (starts.length) this.seek(msAt(editor, direction > 0 ? Math.min(...starts) : Math.max(...starts)));
  }

  /** -1: backwards, 1: on, each twice as fast with every press; 0 stops. On at the normal speed it simply plays. */
  shuttle(direction: 1 | -1 | 0): void {
    const now = this.state.shuttle || (this.state.playing ? 1 : 0);
    if (direction === 0) return void (now && this.togglePlayback());
    const next = now * direction > 0 ? Math.min(FASTEST_SHUTTLE, Math.abs(now) * 2) * direction : direction;
    if (next === now) return;
    if (next === 1) {
      this.#endShuttle();
      return this.togglePlayback();
    }
    const { pickMode } = this.stage.editor;
    if (pickMode === 'gap' || pickMode === 'downbeat') return;
    if (this.state.sound !== 'ready') return this.tell(this.state.sound === 'loading' ? 'editor.sound_loading' : 'editor.no_sound');
    this.closeMenu();
    this.change(endTyping);
    if (this.state.playing) this.togglePlayback();
    this.#shuttleFrom = { ms: this.playback.playheadMs, atMs: this.#now() };
    this.#set({ shuttle: next });
    this.frame();
    this.#stageChanged();
  }

  /** The sound has one direction and goes no faster than the song: here the playhead moves, and is heard as if it were dragged. */
  #wind(nowMs: number): void {
    const { ms, atMs } = this.#shuttleFrom;
    const wanted = ms + (nowMs - atMs) * this.state.shuttle;
    const positionMs = insideSong(this.stage.editor, wanted);
    this.#clock = ask(this.#clock, nowMs, { playing: false, positionMs, held: true });
    this.#send(this.#audio.scrub(positionMs));
    if (positionMs !== wanted) this.#endShuttle();
  }

  #endShuttle(): void {
    if (!this.state.shuttle) return;
    this.#set({ shuttle: 0 });
    const { playheadMs } = momentAt(this.#clock, this.#now());
    this.#clock = ask(this.#clock, this.#now(), { playing: false, positionMs: playheadMs });
    this.#send(this.#audio.scrub(null));
    this.playback = { ...this.playback, playheadMs };
    this.#storeView();
    this.#stageChanged();
  }

  #scrub(ms: number | null): void {
    this.#endAround();
    const positionMs = ms ?? this.playback.playheadMs;
    this.#clock = ask(this.#clock, this.#now(), { playing: this.state.playing, positionMs, held: ms !== null });
    if (this.state.sound === 'ready') this.#send(this.#audio.scrub(ms));
    this.frame();
    this.#stageChanged();
  }

  #playPitch(): void {
    const note = primaryNote(this.stage.editor);
    if (note) this.#sendTone(note.pitch, Math.min(LONGEST_PITCH_MS, secondsOf(this.stage.editor, note) * 1000));
  }

  #sendTone(pitch: number | null, lengthMs?: number): void {
    if (this.state.sound === 'ready') this.#send(this.#audio.tone(pitch, lengthMs));
  }

  setSource(source: Source): void {
    if (!this.state.has.has(source)) return this.tell('editor.no_source');
    this.#set({ source, tracks: tracksFor(source), ...(source !== 'original' && { vocalSource: source }) });
    this.#sendMix();
    this.#storeView();
    void this.#showPeaks();
  }

  /** Mute or solo of one track. What the song has no sound for is told, and nothing changes. */
  switchTrack(name: TrackName, what: keyof TrackSwitches): void {
    const { tracks: before } = this.state;
    const tracks: Tracks = { ...before, [name]: { ...before[name], [what]: !before[name][what] } };
    const played = playedFor(tracks, this.state);
    if (played === null) return this.tell('editor.no_source');
    this.#set({ tracks, ...(played !== 'silence' && played !== 'instrumental' && { source: played }) });
    this.#sendMix();
    this.#storeView();
  }

  /** Whether a track is heard now. */
  isTrackHeard(name: TrackName): boolean {
    return !this.state.muted && isHeard(this.state.tracks, name);
  }

  /** As soon as what is being written is there. */
  async #hear(source: Source): Promise<void> {
    await this.#soundWritten;
    if (!this.#closed && this.state.has.has(source)) this.setSource(source);
  }

  setVolume(volume: number): void {
    this.#set({ volume, muted: false });
    this.#sendMix();
    this.#storeView();
  }

  toggleMuted(): void {
    this.#set({ muted: !this.state.muted });
    this.#sendMix();
  }

  setSpeed(speed: number): void {
    this.#set({ speed });
    if (this.state.sound === 'ready') this.#send(this.#audio.setSpeed(speed));
    this.#storeView();
  }

  toggle(what: 'tones' | 'onlyActiveTones' | 'metronome'): void {
    this.#set({ [what]: !this.state[what] });
    this.playback = { ...this.playback, metronome: this.state.metronome };
    this.#sendPlan();
    this.#storeView();
    this.#stageChanged();
  }

  // ──── Keys ────

  /** Whether the key was the editor's, so the browser does nothing with it. */
  keyDown(press: KeyDown, focus: Focus): boolean {
    // An input method is at work: the key belongs to it
    if (press.isComposing || press.keyCode === 229) return false;
    const keys = keyName(press);
    const { window, menu, find } = this.state;
    const playing = this.state.playing || this.state.shuttle !== 0;
    if (this.record.recording) {
      if (press.repeat || (focus === 'button' && keys !== 'Escape')) return false;
      if (keys === 'Escape') this.record.stop(false);
      else if (keys === 'Space' && !this.#isSamePress(press)) this.record.stop(true);
      return true;
    }
    if (window === 'tap') return this.#tapKey(keys, press, focus);
    if (window) return window === 'selectAll' && !(focus === 'button' && keys === 'Enter') && this.#keyAt('selectAll', keys);
    if (focus === 'find' || focus === 'menuText') return this.#keyAt(focus === 'find' ? 'find' : 'noteMenuText', keys);
    if (focus === 'lyric') return (press.repeat && keys === 'Enter') || this.#keyAt('lyric', keys);
    if (focus === 'text' || (focus === 'button' && (keys === 'Space' || keys === 'Enter'))) return false;
    if (focus === 'slider' && keys.includes('Arrow')) return false;

    if (keys === 'Escape') {
      if (this.state.shuttle) return this.#endShuttle(), true;
      if (this.stage.gesture) return this.pointer.cancel(), true;
      if (this.#stripDrag) return this.strip.cancel(), true;
      if (menu) return this.closeMenu(), true;
      if (find) return this.closeFind(), true;
      if (this.state.regenerate) return this.regenerate.close(), true;
      if (this.state.vibrato) return this.vibrato.close(), true;
      if (this.state.record) return this.record.close(), true;
    }
    const command = lookUpKey(this.stage.editor, keys, { playing });
    if (!command) return false;
    if (press.repeat && !REPEATS.has(command.do)) return true;
    if (keys === 'Space' && this.#isSamePress(press)) return true;
    if (!this.stage.gesture) this.run(command);
    return true;
  }

  #isSamePress({ timeStamp }: KeyDown): boolean {
    const since = timeStamp - this.#lastSpace;
    this.#lastSpace = timeStamp;
    return since < ONE_PRESS_MS;
  }

  #keyAt(place: KeyPlace, keys: string): boolean {
    if (place === 'find' && keys === 'Mod+F') return this.openFind(), true;
    const command = lookUpKey(this.stage.editor, keys, { playing: this.state.playing, place });
    if (!command) return false;
    if (command.do === 'nextMatch') this.goToMatch(command.direction);
    else if (command.do === 'goToLyric') this.goToLyric(command.direction);
    else if (place === 'lyric') this.endLyric({ keep: command.do === 'apply' });
    else if (command.do === 'apply') this.applySelectAll(this.state.whose);
    else if (place === 'find') this.closeFind();
    else if (place === 'noteMenuText') this.closeMenu();
    else this.openWindow(null);
    return true;
  }

  run(command: KeyCommand): void {
    this.closeMenu();
    // The blade goes before what is selected, after what the next click would set or paste
    if (command.do === 'escape' && this.state.tool === 'blade') {
      const { pickMode, aligning, clipboard } = this.stage.editor;
      if (!pickMode && !aligning && !clipboard) return this.useTool('select');
    }
    const { editor } = this.stage;
    const next = runKey(editor, command, keyContext(this.stage, this.playback));
    if (next) {
      this.change(() => next, { show: true, end: command.do === 'resize' ? command.edge : command.do === 'nudgeCleanup' && command.what === 'start' ? 'left' : undefined });
      if (command.do === 'selectNext' && next !== editor) this.#playPitch();
      return;
    }
    switch (command.do) {
      case 'togglePlayback': return this.togglePlayback();
      case 'playPitch': return this.#playPitch();
      case 'save': return void this.save({ force: true });
      case 'find': return this.openFind();
      case 'useTool': return this.useTool(command.tool);
      case 'toggleSnapping': return this.toggleSnapping();
      case 'writeLyric': return this.writeLyric(primaryNote(editor)?.id ?? null);
      case 'openNoteMenu': return this.#openNoteMenu();
      case 'askSelectAll': return this.openWindow('selectAll');
      case 'toggleMidi': return this.toggle('tones');
      case 'toggleMetronome': return this.toggle('metronome');
      case 'seek': return this.seek(this.playback.playheadMs + command.seconds * 1000);
      case 'goToPlace': {
        const beat = nextPlace(editor, command.direction, playheadBeat(this.stage, this.playback), command.all);
        return this.seek(msAt(editor, beat));
      }
      case 'step': {
        const beat = playheadBeat(this.stage, this.playback);
        return this.seek(msAt(editor, command.beats > 0 ? Math.floor(beat + 0.001) + command.beats : Math.ceil(beat - 0.001) + command.beats));
      }
      case 'playAround': return this.playAround();
      case 'zoomWhole': return this.zoomWhole();
      case 'zoomIn': return this.#zoomAround(this.stage.view.zoom * ZOOM_STEP);
      case 'zoomOut': return this.#zoomAround(this.stage.view.zoom / ZOOM_STEP);
      case 'shuttle': return this.shuttle(command.direction);
      case 'toggleMic': return void this.voices.toggleSinging();
      case 'toggleMicTrail': return this.voices.toggleSung();
      case 'toggleVocalTrace': return this.voices.toggleTrace();
      case 'toggleVocalTraceLines': return this.voices.toggleTraceShown();
    }
  }

  // ──── The menu ────

  #openNoteMenu(): void {
    const { editor, view } = this.stage;
    const target = menuOfSelected(editor);
    if (!target) return;
    this.#setView(showBeat(view, target.beat, scrollRange(editor)));
    const at = { x: beatToX(this.stage.view, target.beat), y: pitchToY(this.stage.view, target.pitch) };
    this.#set({ menu: { target, at, typing: true } });
  }

  /** What is in the open menu. */
  menu(): Menu | null {
    const { menu, editor } = this.state;
    if (!menu) return null;
    return menuFor(editor, menu.target, { playheadBeat: playheadBeat(this.stage, this.playback), step: stepOf(editor, this.stage.view) });
  }

  /** An entry was chosen. */
  act(action: MenuAction): void {
    this.closeMenu();
    if ('command' in action) this.run(action.command);
    else if ('edit' in action) this.change(action.edit, { show: true });
    else if ('regenerate' in action) this.regenerate.open(action.regenerate);
    else if ('vibrato' in action) this.vibrato.open(action.vibrato);
    else if ('record' in action) this.record.open(action.record);
    else this.seek(action.seekMs);
  }

  closeMenu(): void {
    this.endLyric();
    if (!this.state.menu) return;
    this.#set({ menu: null });
    this.change(endTyping);
  }

  typeText(text: string): void {
    this.change(editor => setText(editor, text));
  }

  setWordEnd(ends: boolean): void {
    this.change(editor => setWordEnd(editor, ends));
  }

  // ──── Writing on the notes ────

  /** Opens the field on a note, which gets selected. */
  writeLyric(id: number | null): void {
    this.closeMenu();
    const { editor } = this.stage;
    const note = editor.chart.notes.find(n => n.id === id);
    if (!note || !('syllable' in note) || !isEditable(editor, note) || this.state.playing) return;
    this.change(before => selectNote(before, note.id));
    const { view } = this.stage;
    const range = scrollRange(editor);
    // All of it if it fits, its beginning in any case
    this.#setView(showBeat(showBeat(view, note.startBeat + note.duration, range), note.startBeat, range));
    this.#set({ writing: { id: note.id, text: lyricOf(note) } });
  }

  typeLyric(text: string): void {
    const { writing } = this.state;
    if (writing) this.#set({ writing: { ...writing, text } });
  }

  /** Closes the field. `keep`: what was typed goes into the chart, as one undo step. */
  endLyric({ keep = true } = {}): void {
    const { writing } = this.state;
    if (!writing) return;
    this.#set({ writing: null });
    const note = this.stage.editor.chart.notes.find(n => n.id === writing.id);
    // Untouched it stays as it is, whatever it was
    if (keep && note && 'syllable' in note && writing.text !== lyricOf(note)) this.change(editor => setLyric(editor, writing.id, writing.text));
  }

  /** What was typed is kept, and the next or previous syllable is written. At the ends the field closes. */
  goToLyric(direction: 1 | -1): void {
    const { writing } = this.state;
    if (!writing) return;
    this.endLyric();
    const next = nextLyric(this.stage.editor, writing.id, direction);
    if (next) this.writeLyric(next.id);
  }

  // ──── What the pointer does ────

  useTool(tool: EditTool): void {
    this.#set({ tool });
    this.#put({ ...this.stage, blade: tool === 'blade' });
  }

  toggleSnapping(): void {
    const snapping = !this.state.snapping;
    this.#set({ snapping });
    this.#put({ ...this.stage, snapping });
    this.#settings.write(settingKeys.snapping, snapping ? 'on' : 'off').catch(() => {});
  }

  // ──── Finding ────

  openFind(): void {
    this.closeMenu();
    const { find } = this.state;
    this.#set({ find: { query: find?.query ?? '', index: find?.index ?? 0, asked: (find?.asked ?? 0) + 1 } });
  }

  closeFind(): void {
    this.#set({ find: null });
    this.#stageChanged();
  }

  /** The ids of the notes found, in song order. */
  matches(): number[] {
    const { find } = this.state;
    return find ? findNotes(this.stage.editor, find.query).map(note => note.id) : [];
  }

  setQuery(query: string): void {
    const { find } = this.state;
    if (!find) return;
    this.#set({ find: { ...find, query, index: 0 } });
    this.#showMatch();
  }

  goToMatch(direction: 1 | -1): void {
    const { find } = this.state;
    const count = this.matches().length;
    if (!find || !count) return;
    this.#set({ find: { ...find, index: nextMatch(Math.min(find.index, count - 1), direction, count) } });
    this.#showMatch();
  }

  #showMatch(): void {
    const { editor, view } = this.stage;
    const note = findNotes(editor, this.state.find!.query)[this.state.find!.index];
    if (note) this.#setView(centerOn(view, note.startBeat, scrollRange(editor)));
    this.#stageChanged();
  }

  nextProblem(): void {
    this.change(nextProblem);
    const { editor, view } = this.stage;
    const problem = editor.lastProblem;
    if (!problem) return;
    this.seek(msAt(editor, problem.beat), { scroll: false });
    const range = scrollRange(editor);
    // Singing without notes has nothing to see but its length
    this.#setView(problem.kind === 'unsung' ? centerOn(view, problem.beat, range) : showBeat(view, problem.beat, range));
  }

  /** How sure the engine was of the draft, and whose lyrics it has. The song opens without waiting for it, and a song that isn't in the
   * engine's queue has nothing to say. */
  async #lookUpDoubts(): Promise<void> {
    const run = ++this.#doubtsRun;
    const [item, settled] = await Promise.all([
      this.#engine.getProcessingQueue().then(({ items }) => items.find(({ id }) => id === this.#id)).catch(() => null), this.#settings.read(settingKeys.doubts(this.#id)).catch(() => null),
    ]);
    if (!item || this.#closed || run !== this.#doubtsRun) return;
    this.#settledDoubts = readKeys(settled);
    this.#set({ lyrics: item.lyrics_match ?? null });
    this.#late(editor => setDoubts(editor, doubtsOfSong(item).filter(doubt => !this.#settledDoubts.has(doubtKey(doubt)))));
  }

  /** The one shown last is fine, or all of them: they aren't marked any more, also when the song is opened again. */
  dismissDoubt({ all = false } = {}): void {
    const { doubts, lastProblem } = this.stage.editor;
    const gone = all ? doubts : lastProblem && 'doubt' in lastProblem ? [lastProblem.doubt] : [];
    if (!gone.length) return;
    this.change(editor => dismissDoubts(editor, all ? undefined : gone[0]));
    for (const doubt of gone) this.#settledDoubts.add(doubtKey(doubt));
    this.#settings.write(settingKeys.doubts(this.#id), JSON.stringify([...this.#settledDoubts])).catch(() => {});
  }

  /** The selected notes come to the middle of the view. */
  showSelected(): void {
    const { editor, view } = this.stage;
    const { selection } = editor;
    if (selection.kind !== 'notes') return;
    const first = editor.chart.notes.find(n => selection.ids.has(n.id));
    if (first) this.#setView(centerOn(view, first.startBeat, scrollRange(editor)));
  }

  deselect(): void {
    this.change(clearSelection);
  }

  // ──── Timing ────

  /** The next click on the canvas sets it. */
  pick(mode: PickMode): void {
    this.#whilePaused(() => this.change(editor => togglePick(editor, mode)));
  }

  toggleAlign(): void {
    this.#whilePaused(() => this.run({ do: 'toggleAlign' }));
  }

  /** The canvas has to stand still for it. */
  #whilePaused(run: () => void): void {
    if (this.state.playing) this.tell('editor.pause_first');
    else run();
  }

  /** Below 200 the user is asked first, unless they are `sure`. Too low is refused. */
  setBpm(bpm: number, { sure = false } = {}): void {
    const { editor } = this.stage;
    if (!Number.isFinite(bpm) || bpm === editor.chart.bpm) return this.openWindow(null);
    if (bpmConcern(bpm) === 'low' && !sure) {
      this.#set({ lowBpm: { bpm, from: this.state.window } });
      return this.openWindow('lowBpm');
    }
    this.change(before => setBpm(before, bpm));
    if (this.stage.editor.chart.bpm !== bpm) return;
    this.openWindow(null);
    this.tell('editor.bpm_changed', bpm);
  }

  openTapper(): void {
    this.#set({ taps: [] });
    this.openWindow('tap');
  }

  /** `atMs`: when the key or the button was pressed, by the page's clock. */
  tap(atMs: number): void {
    const { taps } = this.state;
    if (atMs - (taps.at(-1) ?? -Infinity) >= ONE_TAP_MS) this.#set({ taps: tap(taps, atMs) });
  }

  clearTaps(): void {
    this.#set({ taps: [] });
  }

  /** What was tapped is the song's tempo; UltraStar's BPM is a multiple of it. */
  useTapped(multiplier: number): void {
    const tapped = tappedBpm(this.state.taps);
    if (tapped !== null) this.setBpm(multipliedBpm(tapped, multiplier));
  }

  #tapKey(keys: string, press: KeyDown, focus: Focus): boolean {
    if (focus === 'button' || (keys !== 'Enter' && keys !== 'Space')) return false;
    if (press.repeat) return true;
    if (keys === 'Enter') this.tap(press.timeStamp);
    else if (!this.#isSamePress(press)) this.togglePlayback();
    return true;
  }

  toggleDownbeatPanel(): void {
    const downbeatPanel = !this.state.downbeatPanel;
    if (downbeatPanel) this.#closePanels();
    this.#set({ downbeatPanel });
    if (!downbeatPanel) this.change(editor => (editor.pickMode === 'downbeat' ? change(editor, { pickMode: null }) : editor));
  }

  #closePanels(): void {
    this.regenerate.close();
    this.vibrato.close();
    this.record.close();
    if (this.state.downbeatPanel) this.toggleDownbeatPanel();
  }

  #makeRoom(): void {
    this.#closePanels();
    this.voices.stop();
  }

  // ──── Windows, the toolbar's layout ────

  openWindow(window: WindowName | null): void {
    this.closeMenu();
    this.#set({ window });
    this.#sendPlan();
    if (window === 'tags' || window === 'backups' || window === 'files') void this.song.load(window);
  }

  setWhose(whose: WhoseNotes): void {
    this.#set({ whose });
  }

  /** The window that Ctrl+A opens in a duet. */
  applySelectAll(whose: WhoseNotes): void {
    if (!whose.active && !whose.other && !whose.linked) return;
    this.#set({ whose, window: null });
    this.change(editor => selectAll(editor, whose));
  }

  writeNotes(text: string): void {
    this.change(editor => setSessionNotes(editor, text));
  }

  toggleTool(id: EditorToolId): void {
    this.#setHidden(toggledTools(this.state.hidden, id));
  }

  showAllTools(): void {
    this.#setHidden(new Set());
  }

  #setHidden(hidden: ReadonlySet<EditorToolId>): void {
    this.#set({ hidden });
    this.#settings.write(settingKeys.hiddenTools, JSON.stringify([...hidden])).catch(() => {});
  }

  // ──── The text ────

  /**
   * The edited text becomes the chart. What belongs to the song and not to the chart (title, artist, language, tags) is saved by
   * the engine first. false: refused, nothing changed, and the user is told why.
   */
  async applyText(text: string): Promise<boolean> {
    const before = this.stage.editor;
    const next = applyChartText(before, text);
    if (next !== before) {
      if (next.revision === before.revision) {
        if (next.notice) this.#tell(noticeText(next.notice, namesOf(before)));
        return false;
      }
      const { song: old } = before;
      const { song } = next;
      try {
        if (!await this.#saveNames(old, song)) return false;
        if (song.draft !== old.draft || song.tags.join() !== old.tags.join()) {
          const { tags, draft } = song;
          await this.#engine.setSongTags(this.#id, { tags: [...tags], draft });
          this.#late(editor => setSong(editor, { tags, draft }));
        }
      } catch (error) {
        this.tell('editor.save_failed', errorText(error));
        return false;
      }
      this.change(editor => applyChartText(editor, text));
      void this.save();
    }
    this.openWindow(null);
    return true;
  }

  /** false: the engine doesn't know the language, and the user is told. */
  async #saveNames(old: Song, { title, artist, language }: Song): Promise<boolean> {
    if (title === old.title && artist === old.artist && language === old.language) return true;
    // An unchanged language isn't sent: the engine looks for its subtitles again
    const [code, second] = language === old.language ? [] : languageCodes(language);
    if (!code && language && language !== old.language) return this.tell('editor.refused_language', language), false;
    await this.#engine.updateMetadata(this.#id, artist, title, code, code ? second ?? '' : undefined);
    this.#late(editor => setSong(editor, { title, artist, language }));
    return true;
  }

  #renaming: Promise<unknown> = Promise.resolve();

  /** Title, artist or language: in the song's file at once, not undone with Ctrl+Z. false: nothing changed, and the user is told why. */
  rename(changes: Partial<Pick<Song, 'title' | 'artist' | 'language'>>): Promise<boolean> {
    // One after the other: each sends all the names
    const done = this.#renaming.then(async () => {
      // Saving writes the same file
      while (this.#saving) await this.#saving;
      const { song } = this.stage.editor;
      const next = { ...song, ...changes };
      if (!next.title || !next.artist) return this.tell('editor.refused_nameless'), false;
      try {
        return await this.#saveNames(song, next);
      } catch (error) {
        this.tell('editor.save_failed', errorText(error));
        return false;
      }
    });
    this.#renaming = done;
    return done;
  }

  /** A change by an answer that comes later, also into the chart from before a drag. */
  #late(update: (editor: EditorState) => EditorState): void {
    this.#put(changeEditor(this.stage, update));
  }

  // ──── What belongs to the song and not to the chart ────

  /** Tags, draft or done: the engine writes them into the song's file at once. false: it couldn't, and the user is told. */
  async setStatus(changes: Partial<Pick<Song, 'tags' | 'draft'>>): Promise<boolean> {
    // Saving writes the same file
    while (this.#saving) await this.#saving;
    try {
      const { tags, draft } = await this.#engine.setSongTags(this.#id, { ...changes, ...(changes.tags && { tags: [...changes.tags] }) } as Partial<TagsAndDraft>);
      this.#late(editor => setSong(editor, { tags, draft }));
      return true;
    } catch (error) {
      this.tell('editor.save_failed', errorText(error));
      return false;
    }
  }

  async markDone(): Promise<boolean> {
    if (!await this.save()) return false;
    return !this.stage.editor.song.draft || this.setStatus({ draft: false });
  }

  /** The engine changed the song (a backup, another chart): it is read again. What wasn't saved is lost, and undo begins anew.
   * `sound`: that may be new as well. false: it couldn't be read; the old one stays. */
  async reload({ sound = true } = {}): Promise<boolean> {
    clearTimeout(this.#saveTimer);
    while (this.#saving) await this.#saving;
    const before = this.stage.editor;
    try {
      const data = await this.#engine.getEditorData(this.#id);
      if (this.#closed) return false;
      const { songDurationSec } = this.stage.editor;
      let editor = openChart(data, { flags: flagsJson(this.stage.editor), sessionNotes: this.stage.editor.sessionNotes });
      if (!editor.songDurationSec) editor = setSongDuration(editor, songDurationSec);
      this.endLyric({ keep: false });
      this.closeMenu();
      this.#put({ ...this.stage, gesture: null, editor, view: settle(this.stage.view, before, editor) });
      this.#set({ saving: 'saved' });
      this.regenerate.close();
      this.vibrato.close();
      this.record.close();
      this.#vocals = new EditedVocals(this.#id, this.#engine, data, editor.chart.cleanup);
      void this.#lookUpDoubts();
      if (sound) await this.#reloadSound('vocals', 'edited', 'original', 'instrumental');
      return true;
    } catch (error) {
      this.tell('editor.load_failed', errorText(error));
      if (unsaved(this.#steady()).chart) this.#scheduleSave(SAVE_AFTER_MS);
      return false;
    }
  }

  // ──── Saving ────

  #scheduleSave(afterMs: number): void {
    if (this.#closed) return;
    clearTimeout(this.#saveTimer);
    this.#saveTimer = setTimeout(() => void this.save(), afterMs);
  }

  /** Saves what isn't saved. true: everything is. `force`: also when nothing changed. */
  async save({ force = false } = {}): Promise<boolean> {
    while (this.#saving) await this.#saving;
    clearTimeout(this.#saveTimer);
    this.#saving = this.#saveNow(force).finally(() => {
      this.#saving = null;
    });
    return this.#saving;
  }

  /** The chart without a drag that is going on. */
  #steady(): EditorState {
    return this.stage.gesture?.before ?? this.stage.editor;
  }

  async #saveNow(force: boolean): Promise<boolean> {
    await this.#storeLocal();
    const sent = this.#steady();
    const changed = unsaved(sent).chart;
    const { cleanup } = sent.chart;
    if (!force && !changed && !this.#vocals.behind(cleanup)) {
      this.#set({ saving: 'saved' });
      return true;
    }
    const failedBefore = this.state.saving === 'failed';
    this.#set({ saving: 'saving' });
    try {
      if (changed) await this.song.beforeSaving();
      // The chart is saved also if the vocals can't be written
      const vocals = this.#followVocals(cleanup);
      await vocals.catch(() => {});
      const { notes, bpm, gapMs, extraHeaders, cleanupSegments } = saveRequest(sent);
      await this.#engine.saveEditorState(this.#id, notes, bpm, gapMs, extraHeaders, cleanupSegments);
      this.#late(editor => markSaved(editor, sent));
      this.song.watchFolder();
      await vocals;
      const now = this.#steady();
      const left = unsaved(now).chart || this.#vocals.behind(now.chart.cleanup);
      this.#set({ saving: left ? 'unsaved' : 'saved' });
      if (left) this.#scheduleSave(SAVE_AFTER_MS);
      return !left;
    } catch (error) {
      this.#set({ saving: 'failed' });
      // It is tried again every ten seconds: told once
      if (force || !failedBefore) this.tell('editor.save_failed', errorText(error));
      this.#scheduleSave(TRY_AGAIN_MS);
      return false;
    }
  }

  /** The edited vocals get the silence that the chart's ranges say. */
  async #followVocals(cleanup: EditorState['chart']['cleanup']): Promise<void> {
    if (!this.#vocals.behind(cleanup)) return;
    try {
      await this.#vocals.follow(cleanup);
    } finally {
      // Saving doesn't wait for the sound
      this.#soundWritten = this.#reloadSound('edited');
    }
  }

  /** Flags and session notes, which the engine doesn't know. */
  async #storeLocal(): Promise<void> {
    const stored = this.#steady();
    if (!unsaved(stored).local) return;
    try {
      await this.#settings.write(settingKeys.flags(this.#id), flagsJson(stored));
      await this.#settings.write(settingKeys.notes(this.#id), stored.sessionNotes);
      this.#late(editor => markLocalSaved(editor, stored));
    } catch (error) {
      this.tell('editor.save_failed', errorText(error));
    }
  }

  #storeView(): void {
    const { zoom, waveform, musicShown, follow: followMode, source, volume, speed, tones, onlyActiveTones, metronome } = this.state;
    const view: ViewSettings = {
      playheadMs: this.playback.playheadMs, middleBeat: this.#startAt ? this.#startAt.middleBeat : middleBeat(this.stage.view),
      zoom, waveform, musicShown, follow: followMode, source, volume, speed, tones, onlyActiveTones, metronome,
    };
    this.#settings.write(settingKeys.view(this.#id), JSON.stringify(view)).catch(() => {});
  }

  /** Before another song is opened or the editor is left. false: something couldn't be saved; the session stays open. */
  async close({ anyway = false } = {}): Promise<boolean> {
    if (this.#closed) return true;
    this.endLyric();
    let saved = await this.save();
    // Changed while it was being saved
    if (!saved && this.state.saving === 'unsaved') saved = await this.save();
    if (!saved && !anyway) return false;
    this.#storeView();
    this.#closed = true;
    clearTimeout(this.#saveTimer);
    this.song.close();
    this.downloads.decline();
    this.record.close();
    this.microphone.close();
    this.#endMessages();
    // Closing is the only way out of the editor: a sound that hangs must not keep anybody in
    let patience: ReturnType<typeof setTimeout> | undefined;
    await Promise.race([this.#audio.close().catch(() => {}), new Promise(done => (patience = setTimeout(done, CLOSE_WITHIN_MS)))]);
    clearTimeout(patience);
    return true;
  }

  /** The beat under the playhead, for what is shown as text. */
  get playheadBeat(): number {
    return beatAt(this.stage.editor, this.playback.playheadMs);
  }
}
