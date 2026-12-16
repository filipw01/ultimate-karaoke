<script context="module">
  let instances = 0;
</script>

<script>
  import { createEventDispatcher, onDestroy, tick } from 'svelte';
  import { previewYouTube, searchYouTube } from '../services/api.js';
  import { findExisting } from '../lib/existingSongs.js';
  import { loadExistingSongs, openExisting } from '../lib/openSong.js';
  import { claimPreview, playbackError, previewErrorText, SLOW_PREVIEW_MS } from '../lib/youtubePreview.js';

  export let disabled = false;
  export let action = 'Download';
  /** Suggest the projects and library songs the query names ("Already in your songs"), so a song isn't added twice. */
  export let suggestExisting = false;
  const dispatch = createEventDispatcher();
  const previewId = `youtube-preview-${++instances}`;
  let query = '';
  let results = null;
  let error = '';
  let pending = null;

  /** The result playing before it is chosen: { url, src, state: 'loading' | 'ready' | 'error', message, slow }. */
  let preview = null;
  let previewRequest = null;
  let releasePreview = null;
  let slowTimer = null;
  let posters = [];

  onDestroy(() => {
    pending?.abort();
    closePreview();
  });

  let existing = [];
  let opening = '';
  let existingError = '';
  $: suggestions = suggestExisting ? findExisting(query, existing) : [];

  async function loadExisting() {
    if (!suggestExisting) return;
    try { existing = await loadExistingSongs(); } catch { existing = []; }
  }

  async function openSuggestion(item) {
    if (opening) return;
    opening = item.key;
    existingError = '';
    try { await openExisting(item); }
    catch (e) { existingError = e.message; }
    finally { opening = ''; }
  }

  function suggestionLabel(item) {
    if (item.kind === 'chart') return 'Song library';
    if (item.session.queue_active) return 'Project · in the processing queue';
    return item.session.has_result ? 'Project · chart ready' : 'Project';
  }

  function durationLabel(seconds) {
    if (!Number.isFinite(seconds)) return '';
    return Math.floor(seconds / 60) + ':' + String(Math.floor(seconds % 60)).padStart(2, '0');
  }

  async function search() {
    if (pending || disabled || !query.trim()) return;
    closePreview();
    const request = new AbortController();
    pending = request;
    results = null;
    error = '';
    try {
      const response = await searchYouTube(query.trim(), request.signal);
      results = response.results;
    } catch (e) {
      if (!request.signal.aborted) error = e.message;
    } finally {
      pending = null;
    }
  }

  function queryChanged() {
    closePreview();
    results = null;
    error = '';
  }

  function choose(video) {
    closePreview();
    dispatch('select', video);
  }

  /** Stops the preview and lets go of its stream. With `focusIndex`, focus goes back to that result's poster. */
  function closePreview(focusIndex = -1) {
    previewRequest?.abort();
    previewRequest = null;
    clearTimeout(slowTimer);
    releasePreview?.();
    releasePreview = null;
    preview = null;
    if (focusIndex >= 0) posters[focusIndex]?.focus();
  }

  function updatePreview(url, changes) {
    if (preview?.url === url) preview = { ...preview, ...changes };
  }

  async function startPreview(video) {
    closePreview();
    releasePreview = claimPreview(() => closePreview());
    const request = new AbortController();
    previewRequest = request;
    preview = { url: video.url, src: '', state: 'loading', message: '', slow: false };
    slowTimer = setTimeout(() => updatePreview(video.url, { slow: true }), SLOW_PREVIEW_MS);
    tick().then(() => document.getElementById(previewId)?.scrollIntoView({ block: 'nearest' }));
    try {
      const src = await previewYouTube(video.url, request.signal);
      if (previewRequest === request) updatePreview(video.url, { src });
    } catch (e) {
      if (previewRequest === request) updatePreview(video.url, { state: 'error', message: previewErrorText(e) });
    } finally {
      if (previewRequest === request) previewRequest = null;
    }
  }

  /** Plays `src` in the <video> once it is known. When the player closes, the stream is let go: pausing alone would
   *  keep the connection to the backend and the decoder. */
  function player(node, src) {
    function load(next) {
      src = next;
      if (!src) return;
      node.src = src;
      node.play()?.catch(() => {});   // autoplay refused: the controls start it
    }
    load(src);
    return {
      update: (next) => next !== src && load(next),
      destroy() {
        node.pause();
        node.removeAttribute('src');
        node.load();
      },
    };
  }
</script>

<details open on:toggle={(e) => !e.currentTarget.open && closePreview()}>
  <summary>Search YouTube</summary>
  <form on:submit|preventDefault={search}>
    <input type="search" bind:value={query} maxlength="200" placeholder="Artist or song title"
           aria-label="Artist or song title on YouTube" disabled={disabled || !!pending}
           on:focus={loadExisting} on:input={queryChanged} />
    <button disabled={disabled || !!pending || !query.trim()}>Search</button>
  </form>
  {#if suggestions.length}
    <section class="existing" aria-label="Already in your songs">
      <h4>Already in your songs</h4>
      <ul>
        {#each suggestions as item (item.key)}
          <li>
            <div class="info">
              <strong>{item.artist || 'Unknown'} — {item.title}</strong>
              <small>{suggestionLabel(item)}</small>
            </div>
            <button type="button" disabled={!!opening || item.session?.queue_active}
                    on:click={() => openSuggestion(item)}>{opening === item.key ? 'Opening…' : 'Open'}</button>
          </li>
        {/each}
      </ul>
      {#if existingError}<p role="alert">{existingError}</p>{/if}
    </section>
  {/if}
  {#if pending}
    <p role="status">Searching YouTube… The first search may take a minute to set up.</p>
  {:else if error}
    <p role="alert">{error}</p>
  {:else if results && !results.length}
    <p role="status">No videos found. Try another artist or title.</p>
  {:else if results}
    <ul aria-label="YouTube search results" class:previewing={!!preview}>
      {#each results as video, index}
        {@const open = preview?.url === video.url}
        <li>
          <button type="button" class="poster" bind:this={posters[index]} aria-expanded={open}
                  aria-controls={open ? previewId : undefined}
                  aria-label={(open ? 'Close the preview of ' : 'Preview ') + video.title}
                  title={open ? 'Close the preview' : 'Play a preview'}
                  on:click={() => (open ? closePreview(index) : startPreview(video))}>
            {#if video.thumbnail}
              <img src={video.thumbnail} alt="" loading="lazy" width="96" height="54"
                   on:error={(e) => (e.currentTarget.style.visibility = 'hidden')} />
            {/if}
            <span class="play" aria-hidden="true">{open ? '■' : '▶'}</span>
          </button>
          <div class="info">
            <strong>{video.title}</strong>
            <small>{[video.channel, durationLabel(video.duration)].filter(Boolean).join(' · ')}</small>
          </div>
          <button type="button" {disabled} aria-label={action + ' ' + video.title}
                  on:click={() => choose(video)}>{action}</button>
          {#if open}
            <div class="preview" id={previewId} role="group" aria-label={'Preview of ' + video.title}>
              {#if preview.state === 'error'}
                <p role="alert">{preview.message}</p>
              {:else}
                <!-- svelte-ignore a11y-media-has-caption -->
                <video use:player={preview.src} poster={video.thumbnail} controls={!!preview.src} preload="auto"
                       on:canplay={() => preview.state === 'loading' && updatePreview(video.url, { state: 'ready' })}
                       on:error={(e) => updatePreview(video.url, {
                         state: 'error', message: playbackError(e.currentTarget.error) })}></video>
                {#if preview.state === 'loading'}
                  <p role="status">Loading preview…{preview.slow ? ' This can take up to a minute.' : ''}</p>
                {/if}
              {/if}
              <div class="preview-actions">
                <a href={video.url} target="_blank" rel="noopener noreferrer">Open on YouTube</a>
                {#if preview.state === 'error'}
                  <button type="button" on:click={() => startPreview(video)}>Try again</button>
                {/if}
                <button type="button" on:click={() => closePreview(index)}>Close preview</button>
              </div>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</details>

<style>
  details { width: 100%; color: #b7c1ce; font-size: 0.85rem; text-align: left; }
  summary { color: #4fc3f7; cursor: pointer; }
  form, li { display: flex; align-items: center; gap: 0.5rem; }
  form { margin-top: 0.5rem; }
  input { flex: 1; min-width: 0; padding: 0.4rem; background: #11111d; color: #eee; border: 1px solid #444;
          border-radius: 5px; font: inherit; }
  button { padding: 0.35rem 0.6rem; color: #8bd6ff; background: #1a263a; border: 1px solid #34516e;
           border-radius: 5px; cursor: pointer; font: inherit; }
  button:disabled { opacity: 0.5; cursor: default; }
  p { margin: 0.5rem 0 0; }
  p[role="alert"] { color: #ff9a94; }
  ul { max-height: 16rem; overflow-y: auto; margin: 0.5rem 0 0; padding: 0; list-style: none; }
  ul.previewing { max-height: 28rem; }
  li { flex-wrap: wrap; justify-content: space-between; padding: 0.5rem 0; border-top: 1px solid #30363d; }
  li .info { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .poster { position: relative; flex: none; width: 96px; height: 54px; padding: 0; overflow: hidden;
            background: #11111d; border-color: #30363d; border-radius: 4px; }
  .poster:hover, .poster[aria-expanded="true"] { border-color: #4fc3f7; }
  .poster:focus-visible { outline: 2px solid #4fc3f7; outline-offset: 2px; }
  img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .play { position: absolute; top: 50%; left: 50%; display: grid; place-items: center; width: 1.6rem; height: 1.6rem;
          transform: translate(-50%, -50%); border-radius: 50%; background: #000b; color: #fff; font-size: 0.7rem;
          line-height: 1; }
  .preview { flex: 1 0 100%; display: grid; gap: 0.35rem; justify-items: start; }
  .preview p { margin: 0; }
  video { display: block; width: 100%; max-width: 22rem; aspect-ratio: 16 / 9; background: #000; border-radius: 6px; }
  .preview-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 0.35rem 0.75rem; }
  .preview-actions a { color: #8bd6ff; }
  .preview-actions button { padding: 0.2rem 0.5rem; }
  small { display: block; color: #a4afbc; }
  .existing { margin-top: .6rem; padding: .5rem .65rem; border: 1px solid #2f6f4f; border-radius: 6px; background: #12231a; }
  .existing h4 { margin: 0; color: #8fdcaa; font-size: .8rem; font-weight: 600; }
  .existing ul { max-height: 12rem; margin-top: .25rem; }
  .existing li:first-child { border-top: 0; }
</style>
