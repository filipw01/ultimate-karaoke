/** What belongs to the song and not to its chart: tags, backups, USDB's chart, its folder, video and pictures. Nothing of it is undone
 * with Ctrl+Z. */
import { addTags, isDuetChart, removeTag } from '@uk/chart';
import type { Singer } from '@uk/chart';
import { makeDuet, makeSolo, renameSingers } from '@uk/editor-model';
import type { Backup, SongAssets, SongOutput, UsdbChart, YouTubeVideo } from '@uk/engine-client';
import { errorText } from './desk.ts';
import type { Desk } from './desk.ts';
import { settingKeys } from './host.ts';
import { typedNames } from './notices.ts';

export interface BackupRule {
  readonly auto: boolean;
  readonly everyMin: number;
}

export const BACKUP_MINUTES: readonly number[] = [5, 10, 30, 60];
const FIRST_RULE: BackupRule = { auto: true, everyMin: 10 };

export function readBackupRule(json: string | null): BackupRule {
  try {
    const { auto, everyMin } = JSON.parse(json ?? 'null') as Partial<BackupRule>;
    return { auto: auto !== false, everyMin: BACKUP_MINUTES.includes(everyMin!) ? everyMin! : FIRST_RULE.everyMin };
  } catch {
    return FIRST_RULE;
  }
}

export interface SongFiles {
  readonly output: SongOutput;
  readonly assets: SongAssets;
  /** When they were read, so a new picture isn't taken from the browser's memory. */
  readonly readAt: number;
}

export interface SongParts {
  /** The newest first; null: not read yet. */
  readonly backups: readonly Backup[] | null;
  readonly backupRule: BackupRule;
  /** null: not read yet. */
  readonly files: SongFiles | null;
  /** The tags of all songs. */
  readonly knownTags: readonly string[];
  /** USDB's charts of this song, the best first, until one is taken or refused. */
  readonly offered: readonly UsdbChart[];
  readonly chosen: UsdbChart | null;
  /** A window asked the engine for something: its buttons wait. */
  readonly busy: boolean;
}

export type Picture = 'cover' | 'background';

export interface VideoChoice {
  readonly include: boolean;
  readonly url: string;
  readonly gapSec: number;
}

const LOOK_AGAIN_MS = 1000;

export class SongTool {
  readonly #desk: Desk;
  readonly #now: () => number;
  #backedUpMs = -Infinity;
  #folderTimer: ReturnType<typeof setTimeout> | undefined;
  #folderError: string | null = null;

  constructor(desk: Desk, now: () => number) {
    this.#desk = desk;
    this.#now = now;
  }

  /** false: it failed, and the user is told. */
  async #do(run: () => Promise<void | boolean>): Promise<boolean> {
    if (this.#desk.state().busy) return false;
    this.#desk.set({ busy: true });
    try {
      return await run() !== false;
    } catch (error) {
      if (!this.#desk.closed()) this.#desk.tell('editor.failed', errorText(error));
      return false;
    } finally {
      this.#desk.set({ busy: false });
    }
  }

  /** Two singers from now on, or new names for the two there are. An empty one is called by its number. */
  nameSingers(first: string, second: string): void {
    this.#desk.set({ window: null });
    const names = typedNames(first, second);
    this.#desk.change(editor => (isDuetChart(editor.chart.notes) ? renameSingers : makeDuet)(editor, names));
  }

  /** One singer again: the other's notes go. */
  makeSolo(keep: Singer): void {
    this.#desk.set({ window: null });
    this.#desk.change(editor => makeSolo(editor, keep));
  }

  /** What a window shows is read when it opens. */
  async load(window: 'tags' | 'backups' | 'files'): Promise<void> {
    const { id, engine, host } = this.#desk;
    try {
      if (window === 'tags') this.#desk.set({ knownTags: await host.knownTags?.() ?? [] });
      else if (window === 'backups') this.#desk.set({ backups: (await engine.listBackups(id)).backups ?? [] });
      else {
        const [output, assets] = await Promise.all([engine.getSongOutput(id), engine.getAssetsMeta(id)]);
        this.#desk.set({ files: { output, assets, readAt: Date.now() } });
      }
    } catch (error) {
      if (!this.#desk.closed()) this.#desk.tell('editor.failed', errorText(error));
    }
  }

  // ──── Tags ────

  /** One tag, or several with commas. They are in the song's file at once. */
  async addTags(typed: string): Promise<boolean> {
    const { tags } = this.#desk.state().editor.song;
    const next = addTags(tags, typed);
    if (next.draftTyped) this.#desk.tell('editor.tags_draft');
    return next.tags.length === tags.length || this.#do(() => this.#desk.setStatus({ tags: next.tags }));
  }

  removeTag(tag: string): Promise<boolean> {
    return this.#do(() => this.#desk.setStatus({ tags: removeTag(this.#desk.state().editor.song.tags, tag) }));
  }

  // ──── Backups ────

  setBackupRule(changes: Partial<BackupRule>): void {
    const backupRule = { ...this.#desk.state().backupRule, ...changes };
    this.#desk.set({ backupRule });
    this.#desk.host.settings.write(settingKeys.backups, JSON.stringify(backupRule)).catch(() => {});
  }

  /** Before changes are saved: the chart as it was before the first one, and then again after some minutes. Without it they are
   * saved all the same. */
  async beforeSaving(): Promise<void> {
    const { auto, everyMin } = this.#desk.state().backupRule;
    if (!auto || this.#now() - this.#backedUpMs < everyMin * 60_000) return;
    try {
      await this.#desk.engine.createBackup(this.#desk.id, { auto: true });
      this.#backedUpMs = this.#now();
    } catch { /* tried again at the next save */ }
  }

  /** As the song is now. */
  backUpNow(): Promise<boolean> {
    return this.#do(async () => {
      if (!await this.#desk.save()) return false;
      await this.#desk.engine.createBackup(this.#desk.id);
      await this.load('backups');
      return true;
    });
  }

  /** The chart as it was then. What it replaces is backed up first. */
  restoreBackup(ts: number): Promise<boolean> {
    return this.#do(async () => {
      if (!await this.#desk.save()) return false;
      await this.#desk.engine.createBackup(this.#desk.id);
      await this.#desk.engine.restoreBackup(this.#desk.id, ts);
      return this.#desk.reload();
    });
  }

  deleteBackup(ts: number): Promise<boolean> {
    return this.#do(async () => {
      await this.#desk.engine.deleteBackup(this.#desk.id, ts);
      await this.load('backups');
    });
  }

  // ──── USDB ────

  /** Asked when a song is opened. The engine asks USDB once for each song and keeps that in its session; it doesn't touch the song's
   * folder. An optional help: if it fails nobody is told. */
  async lookUpUsdb(): Promise<void> {
    const found = await this.#desk.engine.findUsdbCharts(this.#desk.id).catch(() => null);
    if (found?.matches?.length && !this.#desk.closed()) this.#desk.set({ offered: found.matches, chosen: found.matches[0]! });
  }

  choose(id: number): void {
    const { offered } = this.#desk.state();
    this.#desk.set({ chosen: offered.find(chart => chart.id === id) ?? null });
  }

  refuseUsdb(): void {
    this.#desk.set({ offered: [], chosen: null });
  }

  /** USDB's chart in place of this one, which is saved first: the engine keeps it as a backup. */
  useUsdb(): Promise<boolean> {
    return this.#do(async () => {
      const { chosen } = this.#desk.state();
      if (!chosen || !await this.#desk.save()) return false;
      await this.#desk.engine.useUsdbChart(this.#desk.id, chosen.id);
      this.refuseUsdb();
      return this.#desk.reload();
    });
  }

  // ──── Folder, video, pictures ────

  /** The engine writes the song's folder after it has answered. Looks until that is done, and tells if it failed. */
  watchFolder(): void {
    clearTimeout(this.#folderTimer);
    void this.#desk.engine.getSongOutput(this.#desk.id).then(output => {
      if (this.#desk.closed()) return;
      const { files } = this.#desk.state();
      if (files) this.#desk.set({ files: { ...files, output } });
      if (output.error && output.error !== this.#folderError) this.#desk.tell('editor.folder_failed', output.error);
      this.#folderError = output.error ?? null;
      if (output.saving) this.#folderTimer = setTimeout(() => this.watchFolder(), LOOK_AGAIN_MS);
    }, () => {});
  }

  /** Writes the song's folder again. Without an address the engine looks for a video itself. */
  saveVideo({ include, url, gapSec }: VideoChoice): Promise<boolean> {
    return this.#do(async () => {
      await this.#desk.engine.syncSongOutput(this.#desk.id, { include_video: include, video_url: url.trim(), video_gap: gapSec, retry_video: true });
      this.watchFolder();
    });
  }

  /** null: it failed, and the user is told. */
  async searchVideos(query: string): Promise<readonly YouTubeVideo[] | null> {
    let videos: readonly YouTubeVideo[] | null = null;
    await this.#do(async () => {
      videos = (await this.#desk.engine.searchYouTube(query)).results;
    });
    return videos;
  }

  /** The address of a picture, null if the song has none. */
  picture(picture: Picture): string | null {
    const { files } = this.#desk.state();
    if (!files?.assets[picture === 'cover' ? 'cover_ext' : 'background_ext']) return null;
    const { id, engine } = this.#desk;
    return `${picture === 'cover' ? engine.getCoverUrl(id) : engine.getBgImageUrl(id)}?v=${files.readAt}`;
  }

  /** null: the song has none any more. */
  setPicture(picture: Picture, image: Blob | null): Promise<boolean> {
    const { id, engine } = this.#desk;
    return this.#do(async () => {
      if (picture === 'cover') await (image ? engine.uploadCover(id, image) : engine.deleteCover(id));
      else await (image ? engine.uploadBgImage(id, image) : engine.deleteBgImage(id));
      await this.load('files');
    });
  }

  close(): void {
    clearTimeout(this.#folderTimer);
  }
}
