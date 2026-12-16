<script>
  import { createEventDispatcher, onMount } from 'svelte';
  import { SUPPORTED_LANGUAGES } from '../lib/languages.ts';
  import { getProcessingQueue, inspectYouTube, pauseQueue, queueSong, queueYouTubeSong, removeQueuedSong } from '../services/api.js';
  import RetryDialog from './RetryDialog.svelte';
  import SongNameModal from './SongNameModal.svelte';
  import YouTubeAudioPicker from './YouTubeAudioPicker.svelte';

  export let openSession;
  const dispatch = createEventDispatcher();
  const states = {
    waiting: 'Waiting', downloading: 'Downloading from YouTube', separating: 'Separating vocals', lyrics: 'Finding lyrics',
    generating: 'Generating chart', ready: 'Ready to review', failed: 'Needs attention',
  };
  const steps = { tempo: 'Finding tempo', pitch: 'Finding pitches', align: 'Aligning lyrics', notes: 'Building notes', write: 'Writing chart' };
  let filesInput;
  let language = 'en';
  let uploading = '';
  let uploadErrors = [];
  let connectionError = '';
  let items = [];
  let link = '';
  let selectedVideo = null;
  let youtubeMessage = '';
  let paused = false;
  let retrying = null;
  $: working = items.some(item => !['ready', 'failed'].includes(item.state));
  $: addingSong = !!uploading || !!selectedVideo;

  onMount(() => {
    let mounted = true;
    let timer;
    let previousStates = '';
    async function poll() {
      try {
        const data = await getProcessingQueue();
        if (!mounted) return;
        items = data.items;
        paused = data.paused;
        connectionError = '';
        const states = items.map(item => `${item.id}:${item.state}`).join(',');
        if (states !== previousStates) dispatch('change');
        previousStates = states;
      } catch (error) {
        if (mounted) connectionError = error.message;
      } finally {
        if (mounted) timer = setTimeout(poll, 2000);
      }
    }
    poll();
    return () => { mounted = false; clearTimeout(timer); };
  });

  async function addFiles(event) {
    const files = Array.from(event.currentTarget.files);
    event.currentTarget.value = '';
    const batchLanguage = language;
    uploadErrors = [];
    for (const [index, file] of files.entries()) {
      uploading = `Adding ${index + 1} of ${files.length} · ${file.name}`;
      try {
        await queueSong(file, batchLanguage);
      } catch (error) {
        uploadErrors = [...uploadErrors, `${file.name} — ${error.message}`];
      }
    }
    uploading = '';
    dispatch('change');
  }

  async function change(request) {
    try {
      await request();
      const data = await getProcessingQueue();
      [items, paused, connectionError] = [data.items, data.paused, ''];
    } catch (error) {
      connectionError = error.message;
    }
  }

  function selectYouTube({ detail }) {
    if (addingSong) return;
    selectedVideo = detail;
    youtubeMessage = '';
  }

  async function suggestYouTubeSong() {
    const video = await inspectYouTube(selectedVideo.url);
    return { proposal: video };
  }

  function saveYouTubeSong(artist, title, songLanguage, secondLanguage) {
    return queueYouTubeSong(selectedVideo.url, artist, title, songLanguage, secondLanguage);
  }

  function songQueued({ detail }) {
    selectedVideo = null;
    link = '';
    youtubeMessage = `Added ${detail.artist} — ${detail.title} to the queue.`;
    dispatch('change');
  }
</script>

<section aria-label="Processing queue" class="queue">
  <p>Add local audio tagged with the artist and title or named “Artist - Title”, or choose a song from YouTube. Songs run one at a time.</p>
  <div class="controls">
    <label>Song language
      <select bind:value={language} disabled={addingSong}>
        {#each SUPPORTED_LANGUAGES as entry}<option value={entry.code}>{entry.label}</option>{/each}
      </select>
    </label>
    <input hidden type="file" multiple accept="audio/*,.wav,.mp3,.ogg,.m4a,.flac,.opus" bind:this={filesInput} on:change={addFiles} />
    <button disabled={addingSong} on:click={() => filesInput.click()}>Add audio files…</button>
  </div>
  <YouTubeAudioPicker bind:link action="Add to queue" disabled={addingSong} on:select={selectYouTube} />
  {#if uploading}<p role="status">{uploading}</p>{/if}
  {#if youtubeMessage}<p role="status">{youtubeMessage}</p>{/if}
  {#each uploadErrors as error}<p class="error" role="alert">{error}</p>{/each}
  {#if connectionError}<p class="error" role="alert">{connectionError}</p>{/if}
  {#if working || paused}
    <div class="controls pause">
      <button on:click={() => change(() => pauseQueue(!paused))}>{paused ? 'Continue' : 'Pause'}</button>
      {#if paused}<span role="status">{items.some(item => !['ready', 'failed', 'waiting'].includes(item.state))
        ? 'Pausing after the current step' : 'Paused'}</span>{/if}
    </div>
  {/if}
  {#if items.length}
    <ol>
      {#each items as item (item.id)}
        <li>
          <div>
            <strong>{[item.artist, item.title].filter(Boolean).join(' – ') || item.filename}</strong>
            <span>{(item.state === 'generating' && steps[item.progress?.step]) || states[item.state]}{item.state === 'generating' && item.progress?.percent != null ? ` · ${item.progress.percent}%` : ''}
              {#if item.draft}<em class="draft-badge" title="Generated by the app and not marked done yet: singable, but it may be inaccurate">Draft</em>{/if}</span>
            {#if item.error}<small class="error">{item.error}</small>
              {@const log = item.steps?.find(step => step.state === 'failed')?.log}
              {#if log}<details><summary>Log of this step</summary><pre>{log.join('\n')}</pre></details>{/if}
            {:else if item.alignment}<small>{item.alignment}</small>{/if}
            {#if item.autosave_error}<small class="error">Not saved in your songs folder: {item.autosave_error}</small>
            {:else if item.song_path}<small title={item.song_path}>In your songs folder{item.draft ? ' as a draft' : ''}{item.tags?.length ? ` · ${item.tags.join(', ')}` : ''}</small>{/if}
          </div>
          <div class="actions">
            {#if item.state === 'ready' || item.state === 'failed'}
              <button on:click={() => openSession(item)}>{item.state === 'ready' ? 'Review chart' : 'Open song'}</button>
              <button on:click={() => retrying = item}>Retry…</button>
            {/if}
            {#if ['ready', 'failed', 'waiting'].includes(item.state)}
              <button title="Take it out of this list. The song stays in your projects."
                aria-label="Take {item.title || item.filename} out of the queue" on:click={() => change(() => removeQueuedSong(item.id))}>✕</button>
            {/if}
          </div>
        </li>
      {/each}
    </ol>
  {/if}
</section>

{#if retrying}
  <RetryDialog item={retrying} on:cancel={() => retrying = null} on:queued={() => { retrying = null; change(() => {}); }} />
{/if}

{#if selectedVideo}
  <SongNameModal artist={selectedVideo.song?.artist || ''}
    title={selectedVideo.song?.title || ''} {language} identify={!selectedVideo.song}
    canCancel confirmLabel="Add to queue" saveSong={saveYouTubeSong} suggestSong={suggestYouTubeSong}
    on:confirm={songQueued} on:cancel={() => selectedVideo = null} />
{/if}

<style>
  .queue { background: #161b22; color: #d3dae3; border: 1px solid #30363d; border-radius: 10px; padding: 1rem; margin-bottom: 1.5rem; }
  p { margin: 0 0 .75rem; line-height: 1.5; font-size: .88rem; }
  .controls, label { display: flex; align-items: center; flex-wrap: wrap; gap: .6rem; }
  select, button { font: inherit; color: inherit; background: #21262d; border: 1px solid #484f58; border-radius: 5px; padding: .4rem .6rem; }
  button { cursor: pointer; color: #90caf9; }
  button:disabled { opacity: .5; }
  /* A long queue scrolls inside the panel, so the library and projects below stay in reach */
  ol { list-style: none; padding: 0; margin-bottom: 0; max-height: min(28rem, 55vh); overflow-y: auto; }
  li { border-top: 1px solid #30363d; padding: .65rem 0; display: flex; justify-content: space-between; align-items: center; gap: .6rem; }
  li div { min-width: 0; overflow-wrap: anywhere; }
  .pause { margin-top: .75rem; }
  li .actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: .4rem; flex-shrink: 0; }
  details { font-size: .8rem; color: #a7b3c2; }
  pre { max-height: 12rem; overflow: auto; white-space: pre-wrap; }
  span, small { display: block; color: #a7b3c2; font-size: .85rem; }
  .error { color: #ffaba2; }
  .draft-badge { margin-left: .4rem; padding: 0 .4rem; border: 1px solid #d29922; border-radius: 8px; color: #e3b341;
                 font-size: .72rem; font-style: normal; font-weight: 600; }
</style>
