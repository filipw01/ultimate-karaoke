/** "Already in your songs": the projects and song-library charts that a YouTube search seems to be looking for, so a
 * song isn't downloaded and processed twice. Pure functions; the data comes from openSong.js's loadExistingSongs. */

/** Lowercase words without accents or punctuation ("Don’t Stop" → ["dont", "stop"]). */
export function words(text) {
  return (text || '').normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase()
    .replace(/['’`]/g, '').split(/[^\p{L}\p{N}]+/u).filter(Boolean);
}

// Words that YouTube titles add and songs rarely have: ignored when the query is matched against a song
const NOISE = new Set(['official', 'video', 'music', 'audio', 'lyric', 'lyrics', 'hd', 'hq', '4k', 'mv', 'clip',
                       'remastered', 'remaster', 'version', 'visualizer', 'live', 'feat', 'ft', 'with', 'karaoke']);

function contains(haystack, needle) {
  return needle.length > 0 && needle.every(word => haystack.includes(word));
}

/**
 * The songs among `songs` ({artist, title, ...}) that `query` names, best first, at most `limit`. A song matches when
 * every typed word is in its artist and title ("abba honey"), or when its whole title and artist are in the query
 * ("ABBA - Honey, Honey (Official Video)").
 */
export function findExisting(query, songs, limit = 5) {
  const typed = words(query).filter(word => !NOISE.has(word));
  if (!typed.length || typed.join('').length < 3) return [];
  const found = [];
  for (const song of songs || []) {
    const artist = words(song.artist);
    const title = words(song.title);
    if (!title.length) continue;
    const both = [...artist, ...title];
    const titleNamed = contains(typed, title);
    const artistNamed = contains(typed, artist);
    if (!contains(both, typed) && !(titleNamed && artistNamed)) continue;
    // Best: the whole title and artist named, then the whole title, then the fewest extra words in the song
    found.push({ song, rank: [-(titleNamed + artistNamed), -titleNamed, both.length - typed.length] });
  }
  found.sort((a, b) => a.rank[0] - b.rank[0] || a.rank[1] - b.rank[1] || a.rank[2] - b.rank[2]);
  return found.slice(0, limit).map(({ song }) => song);
}

/** Library charts and projects as one list for findExisting: {kind: 'chart'|'project', artist, title, key, ...}. A
 * project opened from a library chart is listed once, as the project. */
export function existingSongs({ charts = [], sessions = [] } = {}) {
  const projects = sessions.map(session => ({ kind: 'project', key: `project:${session.id}`, artist: session.artist,
                                              title: session.title, session }));
  const projectNames = new Set(projects.map(p => words(`${p.artist} ${p.title}`).join(' ')));
  const library = charts
    .filter(chart => !projectNames.has(words(`${chart.artist} ${chart.title}`).join(' ')))
    .map(chart => ({ kind: 'chart', key: `chart:${chart.chart}`, artist: chart.artist, title: chart.title, chart }));
  return [...projects, ...library];
}
