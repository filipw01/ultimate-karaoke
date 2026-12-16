/** Opening a song in the app: a saved project (session), or a chart session the backend just created. Shared by the
 * home page and the YouTube search's "already in your songs" suggestions. */
import { currentStep, sessionId, uploadData, lyricsData, generationResult } from '../stores/appStore.js';
import { resumeSession, getAudioUrl, listSessions, getSongSettings, listLibraryCharts, openLibraryChart } from '../services/api.js';
import { existingSongs } from './existingSongs.js';

export async function openSession(session) {
  try {
    const data = await resumeSession(session.id, { silent: true });
    sessionId.set(data.session_id);
    const hasVocals = data.has_vocals !== false;
    const hasOriginal = data.has_original === true;
    uploadData.set({
      filename: data.filename,
      hasVocals,
      hasOriginal,
      vocalUrl: hasVocals ? getAudioUrl(data.session_id, 'vocals') : (hasOriginal ? getAudioUrl(data.session_id, 'original') : null),
    });
    lyricsData.set({
      text: data.lyrics || '',
      artist: data.artist || '',
      title: data.title || '',
      language: data.language || 'en',
      language2: data.language2 || '',
      syllableCount: data.syllable_count || 0,
      lineCount: data.line_count || 0,
      preview: [],
    });
    if (data.has_result) {
      generationResult.set(data.result || {});
      currentStep.set(4);
    } else if (session.state === 'failed' && !hasVocals) {
      currentStep.set(1);
    } else {
      currentStep.set(2);
    }
  } catch (e) {
    const msg = e?.message || '';
    const isAudioMissing = msg.includes('404') || msg.toLowerCase().includes('audio') || msg.toLowerCase().includes('no longer');
    if (isAudioMissing) {
      // Audio files deleted — load what we know from the session list and go to Step 1
      console.log('[Session] Audio missing — opening at Step 1:', session.id);
      sessionId.set(session.id);
      uploadData.set({ filename: null, hasVocals: false, hasOriginal: false, vocalUrl: null });
      lyricsData.set({
        text: '',
        artist: session.artist || '',
        title: session.title || '',
        language: 'en',
        syllableCount: 0,
        lineCount: 0,
        preview: [],
      });
      currentStep.set(1);
    } else {
      console.error('Failed to open session:', e);
    }
  }
}

/** A session with a chart (import, song library): straight to the editor. */
export function enterEditor(data) {
  sessionId.set(data.session_id);
  const hasVocals = !!data.has_vocals;
  const hasOriginal = !!data.has_original;
  uploadData.set({
    filename: data.filename,
    hasVocals,
    vocalsFilename: data.vocals_filename || null,
    hasOriginal,
    vocalUrl: hasVocals ? getAudioUrl(data.session_id, 'vocals') : (hasOriginal ? getAudioUrl(data.session_id, 'original') : null),
  });
  lyricsData.set({
    text: data.lyrics || '',
    artist: data.artist || '',
    title: data.title || '',
    language: data.language || 'en',
    language2: data.language2 || '',
    syllableCount: data.syllable_count || 0,
    lineCount: data.line_count || 0,
    preview: [],
  });
  generationResult.set(data.result || {});
  currentStep.set(4);
}

// ── Songs you already have (projects and the song library), for the YouTube search's suggestions ──
let cached = null;   // {at, folder, songs}
const CACHE_MS = 30_000;

/** Projects and song-library charts as one list (existingSongs), loaded once per half minute. A library that can't
 * be read leaves just the projects. */
export async function loadExistingSongs() {
  if (cached && Date.now() - cached.at < CACHE_MS) return cached.songs;
  const [sessions, library] = await Promise.all([
    listSessions().then(data => data.sessions || []).catch(() => []),
    getSongSettings()
      .then(settings => settings.folder ? listLibraryCharts(settings.folder).then(r => ({ folder: settings.folder, charts: r.charts })) : null)
      .catch(() => null),
  ]);
  cached = { at: Date.now(), folder: library?.folder || '', songs: existingSongs({ sessions, charts: library?.charts || [] }) };
  return cached.songs;
}

/** Open a suggestion from loadExistingSongs: a project where it was left, a library chart in the editor. */
export async function openExisting(item) {
  if (item.kind === 'project') return openSession(item.session);
  const data = await openLibraryChart(cached?.folder || '', item.chart.chart);
  cached = null;   // opening a chart makes it a project
  enterEditor(data);
}
