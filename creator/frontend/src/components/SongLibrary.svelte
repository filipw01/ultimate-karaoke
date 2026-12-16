<script>
  import { createEventDispatcher, onMount } from 'svelte';
  import { open as chooseDirectory } from '@tauri-apps/plugin-dialog';
  import { getSongSettings, inTauriApp, listLibraryCharts, openLibraryChart, saveSongSettings } from '../services/api.js';
  import { knownTags, matchesTagFilter, searchText } from '../lib/songTags.js';

  const dispatch = createEventDispatcher();
  const storageKey = 'songLibraryFolder';
  let folder = '';
  let typedFolder = '';
  let songs = [];
  let query = '';
  let tagFilter = '';   // '', 'draft' or 'tag:<tag>' (lib/songTags.js)
  let busy = false;
  let opening = '';
  let error = '';
  let active = true;
  $: terms = query.toLowerCase().trim().split(/\s+/).filter(Boolean);
  $: libraryTags = knownTags(songs.map(song => song.tags || []));
  $: hasDrafts = songs.some(song => song.draft);
  $: matches = songs.filter(song => {
    const text = searchText(song);
    return matchesTagFilter(song, tagFilter) && terms.every(term => text.includes(term));
  });

  onMount(() => {
    restoreLibraryFolder();
    return () => { active = false; };
  });

  async function restoreLibraryFolder() {
    let saved = '';
    try {
      const settings = await getSongSettings();
      saved = settings.folder || '';
    } catch {
      // Keep the previous UI-only preference as a fallback if settings aren't available yet.
    }
    saved ||= localStorage.getItem(storageKey) || '';
    if (saved && active) {
      folder = typedFolder = saved;
      await scan(saved);
    }
  }

  async function scan(path) {
    if (busy || !path.trim()) return;
    busy = true;
    error = '';
    try {
      const result = await listLibraryCharts(path);
      const settings = await getSongSettings();
      if (settings.folder !== path) await saveSongSettings({ ...settings, folder: path });
      folder = typedFolder = path;
      songs = result.charts;
      query = '';
      tagFilter = '';
      localStorage.setItem(storageKey, path);
    } catch (e) {
      error = e.message;
    } finally {
      busy = false;
    }
  }

  async function choose() {
    try {
      const path = await chooseDirectory({ directory: true, title: 'Choose your UltraStar songs folder',
                                           defaultPath: folder || undefined });
      if (path) await scan(path);
    } catch (e) {
      error = e.message || String(e);
    }
  }

  async function open(song) {
    if (opening || busy) return;
    opening = song.chart;
    error = '';
    try {
      const session = await openLibraryChart(folder, song.chart);
      if (active) dispatch('open', session);
    } catch (e) {
      error = e.message;
    } finally {
      opening = '';
    }
  }

  function openOnKey(event, song) {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      open(song);
    }
  }
</script>

<section class="library" aria-label="Song library">
  <h2>Song library <span class="count">{songs.length ? `${matches.length} of ${songs.length}` : ''}</span></h2>
  {#if inTauriApp}
    <div class="controls">
      <button on:click={choose} disabled={busy || !!opening}>{folder ? 'Change folder' : 'Choose songs folder'}</button>
      {#if folder}
        <button on:click={() => scan(folder)} disabled={busy || !!opening}>Refresh</button>
        <span class="path">{folder}</span>
      {/if}
    </div>
  {:else}
    <form class="controls" on:submit|preventDefault={() => scan(typedFolder.trim())}>
      <input type="text" bind:value={typedFolder} aria-label="Songs folder path" placeholder="Full path to your songs folder" />
      <button disabled={busy || !!opening || !typedFolder.trim()}>Scan folder</button>
    </form>
  {/if}

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if busy}
    <p class="library-status" role="status">Finding charts…</p>
  {:else if songs.length}
    <div class="search-row">
      <input type="search" bind:value={query}
        aria-label="Search song library" placeholder="Search title, artist, year, language, genre, tags, BPM, filename…" />
      {#if hasDrafts || libraryTags.length}
        <select bind:value={tagFilter} aria-label="Show songs by tag">
          <option value="">All songs</option>
          {#if hasDrafts}<option value="draft">Drafts</option>{/if}
          {#each libraryTags as tag (tag)}<option value={`tag:${tag}`}>{tag}</option>{/each}
        </select>
      {/if}
    </div>
    {#if matches.length}
      <div class="table-scroll" role="region" aria-label="Song library results">
        <table>
          <thead>
            <tr>
              <th>Title</th><th>Artist</th><th>Year</th><th>Language</th>
              <th>Genre</th><th>Tags</th><th>BPM</th><th>Gap</th><th>Chart file</th>
            </tr>
          </thead>
          <tbody>
            {#each matches as song (song.chart)}
              <tr class="song-row" role="button" tabindex="0" on:click={() => open(song)}
                  on:keydown={(event) => openOnKey(event, song)} aria-label={`Open ${song.artist ? `${song.artist} — ` : ''}${song.title}`}>
                <td class="title-cell"><button on:click|stopPropagation={() => open(song)}
                  on:keydown|stopPropagation disabled={!!opening}>
                  {opening === song.chart ? 'Opening…' : song.title}
                </button></td>
                <td>{song.artist || '—'}</td><td>{song.year || '—'}</td><td>{song.language || '—'}</td>
                <td>{song.genre || '—'}</td>
                <td class="tags-cell">{#if song.draft}<span class="draft-badge" title="Generated by the app and not marked done yet: singable, but it may be inaccurate">Draft</span>{/if}{song.tags?.join(', ') || (song.draft ? '' : '—')}</td>
                <td>{song.bpm || '—'}</td><td>{song.gap || '—'}</td>
                <td class="chart-cell">{song.chart}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="library-status">No matching songs.</p>
    {/if}
  {:else if folder && !error}
    <p class="library-status">No UltraStar charts found in this folder.</p>
  {:else}
    <p class="library-status">Choose a songs folder to see its charts.</p>
  {/if}
</section>

<style>
  .library { flex: none; display: flex; flex-direction: column; margin: .25rem 0 1.25rem; }
  h2 { display: flex; align-items: baseline; gap: .55rem; flex: none; font-size: 1.05rem; color: #cbd5e1; margin: 0 0 .45rem; }
  .count { color: #718096; font-size: .78rem; font-weight: 400; }
  .controls { flex: none; display: flex; flex-wrap: wrap; align-items: center; gap: .5rem; margin-bottom: .55rem; }
  input { box-sizing: border-box; padding: .55rem; background: #0f172a; border: 1px solid #334155; border-radius: 6px; color: #e2e8f0; }
  input[type="text"] { flex: 1; min-width: 12rem; }
  .search-row { flex: none; display: flex; gap: .5rem; margin-bottom: .5rem; }
  input[type="search"] { flex: 1; min-width: 0; }
  select { flex: none; max-width: 14rem; padding: .5rem; background: #0f172a; border: 1px solid #334155; border-radius: 6px; color: #e2e8f0; font: inherit; font-size: .85rem; }
  button { background: #1e293b; border: 1px solid #334155; color: #cbd5e1; border-radius: 6px; padding: .45rem .7rem; cursor: pointer; }
  button:hover:not(:disabled) { border-color: #4fc3f7; }
  button:disabled { opacity: .65; cursor: wait; }
  .path, p { color: #94a3b8; font-size: .85rem; overflow-wrap: anywhere; }
  .error { color: #fca5a5; }
  .library-status { margin: 0; padding: .8rem 0; }
  /* Its own scroll area, as tall as the window allows but never squeezed below a few rows */
  .table-scroll { height: clamp(14rem, calc(100vh - 22rem), 40rem); overflow: auto; border: 1px solid #30363d; border-radius: 8px; background: #0d1117; }
  table { width: 100%; min-width: 980px; border-collapse: separate; border-spacing: 0; font-size: .82rem; }
  th { position: sticky; top: 0; z-index: 1; background: #161b22; color: #9fb0c5; text-align: left; font-weight: 600; }
  th, td { padding: .55rem .7rem; border-bottom: 1px solid #21262d; white-space: nowrap; }
  .song-row { cursor: pointer; }
  tbody .song-row:hover, tbody .song-row:focus { background: #141d29; outline: none; }
  .title-cell button { border: 0; padding: 0; background: transparent; color: #dce8f7; text-align: left; font: inherit; }
  .title-cell button:hover:not(:disabled) { color: #4fc3f7; }
  .chart-cell { color: #7f8da1; }
  .tags-cell { color: #8fb3d9; }
  .draft-badge { margin-right: .35rem; padding: 0 .4rem; border: 1px solid #d29922; border-radius: 8px; color: #e3b341;
                 font-size: .72rem; font-weight: 600; }
</style>
