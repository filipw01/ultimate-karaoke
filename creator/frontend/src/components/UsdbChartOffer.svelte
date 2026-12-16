<script>
  // The first time a processed song opens in the editor: its chart on USDB (usdb.animux.de), if there is one, offered
  // in place of the generated chart. The backend looks each song up once, and skips imported charts and songs
  // without a USDB account in Settings.
  import { createEventDispatcher, onMount } from 'svelte';
  import { findUsdbCharts, useUsdbChart } from '../services/api.js';
  import { showConfirm, showAlert } from '../stores/dialogStore.js';

  export let sessionId;

  const dispatch = createEventDispatcher();
  let matches = [];
  let chosen = null;
  let applying = false;

  onMount(async () => {
    try {
      const found = await findUsdbCharts(sessionId);
      matches = found.matches || [];
      chosen = matches[0]?.id ?? null;
    } catch (e) {
      console.warn('[USDB] lookup failed', e);   // an optional helper: the editor works without it
    }
  });

  function label(song) {
    const extras = [song.edition, song.language, song.golden_notes ? 'golden notes' : '', `${song.views} views`]
      .filter(Boolean).join(' · ');
    return `${song.artist} — ${song.title}${extras ? ` (${extras})` : ''}`;
  }

  async function useChart() {
    const song = matches.find(m => m.id === chosen);
    if (!song) return;
    const ok = await showConfirm(
      `Replace the generated chart with USDB's chart of "${song.artist} — ${song.title}"` +
      `${song.creator ? ` by ${song.creator}` : ''}?\n\n` +
      'Notes, BPM and GAP come from USDB. Its timing follows the audio its creator used, so check the GAP ' +
      'against this song. The generated chart is kept in Backups.',
      { title: 'Use the USDB chart', confirmLabel: 'Replace chart', danger: true });
    if (!ok) return;
    applying = true;
    try {
      await useUsdbChart(sessionId, song.id);
      matches = [];
      dispatch('applied', { song });
    } catch (e) {
      await showAlert(e.message.replace(/^API error \d+: /, ''), { title: "Couldn't use the USDB chart" });
    } finally {
      applying = false;
    }
  }
</script>

{#if matches.length}
  <div class="usdb-offer" role="status">
    <span class="usdb-offer-text">
      {matches.length === 1 ? 'This song has a chart on USDB:' : `This song has ${matches.length} charts on USDB:`}
    </span>
    {#if matches.length === 1}
      <span class="usdb-offer-song" title={matches[0].url}>{label(matches[0])}</span>
    {:else}
      <select bind:value={chosen} aria-label="USDB chart">
        {#each matches as song (song.id)}
          <option value={song.id}>{label(song)}</option>
        {/each}
      </select>
    {/if}
    <button class="usdb-offer-use" disabled={applying} on:click={useChart}>{applying ? 'Loading…' : 'Use this chart'}</button>
    <button class="usdb-offer-dismiss" disabled={applying} on:click={() => (matches = [])}>Keep generated</button>
  </div>
{/if}

<style>
  .usdb-offer {
    position: fixed; top: 64px; left: 50%; transform: translateX(-50%); z-index: 50;
    display: flex; align-items: center; gap: .5rem; flex-wrap: wrap; max-width: calc(100% - 2rem);
    padding: .5rem .75rem; border: 1px solid #2f6f9f; border-radius: 8px; background: #0f2233ee; color: #e2e8f0;
    font-size: .85rem; box-shadow: 0 4px 16px #0008;
  }
  .usdb-offer-song { font-weight: 600; }
  select, button { font: inherit; color: inherit; padding: .25rem .55rem; border: 1px solid #485565; border-radius: 5px; background: #0d1117; }
  select { max-width: 32rem; }
  button { cursor: pointer; background: #21262d; }
  .usdb-offer-use { background: #1f6feb; border-color: #1f6feb; }
  button:disabled { opacity: .6; cursor: default; }
</style>
