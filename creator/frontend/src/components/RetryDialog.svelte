<script>
  /**
   * "Retry…" for a song in the processing queue: from which step, with which choice for that step, and what stays as it
   * is (asked from the server while choosing). The chart the song has now is kept as a backup.
   */
  import { createEventDispatcher, onDestroy, onMount } from 'svelte';
  import { planQueueRetry, retryQueuedSong } from '../services/api.js';
  import { CHOICES, STEP_NAMES, initialValues, planText, retryRequest, startStep } from '../lib/retry.js';

  export let item;
  const dispatch = createEventDispatcher();
  const name = [item.artist, item.title].filter(Boolean).join(' – ') || item.filename;
  const hasChart = !!item.alignment;
  const isDone = hasChart && !item.draft;

  let step = startStep(item);
  let values = initialValues(item, step);
  let text = '';
  let url = '';
  let artist = item.artist || '';
  let title = item.title || '';
  let replaceDone = false;
  let plan = null;
  let problem = '';
  let saving = false;
  let asked = 0;

  $: body = retryRequest(item, step, values, { text, url, artist, title, replaceDone });
  $: missing = !artist.trim() || !title.trim() ? 'Enter the artist and the title'
    : step === 'lyrics' && values.source === 'text' && !text.trim() ? 'Paste the lyrics'
    : isDone && !replaceDone ? 'Confirm that the chart may be replaced' : '';
  // The text itself doesn't change the plan
  $: askPlan(step, values, url, step === 'lyrics' && values.source === 'text' && !text.trim());

  async function askPlan(_step, _values, _url, noText) {
    const mine = ++asked;
    problem = '';
    try {
      const answer = await planQueueRetry(item.id, retryRequest(item, step, values, { text: noText ? '…' : text, url }));
      if (mine === asked) plan = planText(answer);
    } catch (error) {
      if (mine === asked) [plan, problem] = [null, words(error)];
    }
  }

  const words = error => error.message.replace(/^API error \d+: /, '');

  function chooseStep() {
    values = initialValues(item, step);
  }

  async function retry() {
    if (missing || saving) return;
    saving = true;
    try {
      await retryQueuedSong(item.id, body);
      dispatch('queued');
    } catch (error) {
      problem = words(error);
    } finally {
      saving = false;
    }
  }

  let overflow = '';
  let first;
  onMount(() => {
    overflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    first?.focus();
  });
  onDestroy(() => { document.body.style.overflow = overflow; });
</script>

<svelte:window on:keydown={event => { if (event.key === 'Escape' && !saving) dispatch('cancel'); }} />

<div class="backdrop">
  <form class="dialog" role="dialog" aria-modal="true" aria-labelledby="retry-title" on:submit|preventDefault={retry}>
    <h2 id="retry-title">Retry {name}</h2>
    {#if !item.artist || !item.title}
      <div class="names">
        <label>Artist <input bind:value={artist} /></label>
        <label>Title <input bind:value={title} /></label>
      </div>
    {/if}
    <label>Start from
      <select bind:value={step} bind:this={first} on:change={chooseStep}>
        {#each Object.entries(STEP_NAMES) as [value, label]}<option {value}>{label}</option>{/each}
      </select>
    </label>
    {#each CHOICES[step] || [] as choice (step + choice.name)}
      {#if !choice.when || Object.entries(choice.when).every(([key, value]) => values[key] === value)}
        <label>{choice.label}
          <select bind:value={values[choice.name]}>
            {#each choice.options.filter(([value]) => value !== 'chart' || hasChart) as [value, label]}<option {value}>{label}</option>{/each}
          </select>
        </label>
      {/if}
    {/each}
    {#if step === 'lyrics' && values.source === 'text'}
      <label>Lyrics <textarea rows="8" bind:value={text} placeholder="One line of the song per line"></textarea></label>
    {/if}
    {#if step === 'download'}
      <label>YouTube link <input bind:value={url} placeholder="Leave empty for the same video" /></label>
    {/if}
    {#if plan}
      <p>Runs again: {plan.rerun}.{#if plan.reused}<br />Kept as it is: {plan.reused}.{/if}</p>
    {/if}
    {#if problem}<p class="error" role="alert">{problem}</p>{/if}
    {#if isDone}
      <label class="check"><input type="checkbox" bind:checked={replaceDone} />
        This chart is marked done. Replace it; the old one is kept as a backup.</label>
    {:else if hasChart}
      <p>The chart it has now is kept as a backup.</p>
    {/if}
    <div class="actions">
      <button type="button" on:click={() => dispatch('cancel')} disabled={saving}>Cancel</button>
      <span title={missing}><button class="primary" disabled={!!missing || !!problem && !plan || saving}>{saving ? 'Adding…' : 'Retry'}</button></span>
    </div>
  </form>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(0, 0, 0, .6); z-index: 1000; display: flex; align-items: center;
              justify-content: center; padding: 1rem; overscroll-behavior: contain; }
  .dialog { background: #161b22; color: #d3dae3; border: 1px solid #30363d; border-radius: 10px; padding: 1.25rem;
            width: min(32rem, 100%); max-height: 88vh; overflow-y: auto; display: flex; flex-direction: column; gap: .75rem; }
  h2 { margin: 0; font-size: 1.1rem; overflow-wrap: anywhere; }
  p { margin: 0; font-size: .85rem; line-height: 1.5; color: #a7b3c2; }
  label { display: flex; flex-direction: column; gap: .25rem; font-size: .85rem; color: #a7b3c2; }
  .names { display: flex; flex-wrap: wrap; gap: .6rem; }
  .names label { flex: 1 1 12rem; }
  .check { flex-direction: row; align-items: center; gap: .5rem; color: #e3b341; }
  input, select, textarea, button { font: inherit; font-size: .92rem; color: #d3dae3; background: #21262d; border: 1px solid #484f58;
                                    border-radius: 5px; padding: .4rem .6rem; }
  textarea { resize: vertical; }
  .actions { display: flex; justify-content: flex-end; gap: .6rem; }
  button { cursor: pointer; color: #90caf9; }
  .primary { background: #1976d2; border-color: #1976d2; color: white; }
  button:disabled { opacity: .5; cursor: not-allowed; }
  .error { color: #ffaba2; }
</style>
