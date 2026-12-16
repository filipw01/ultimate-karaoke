<script>
  import { createEventDispatcher, onMount } from 'svelte';
  import { getSongSettings, saveSongSettings, getUsdbAccount, setUsdbAccount } from '../services/api.js';
  import { songSettingsRevision } from '../stores/appStore.js';

  const dispatch = createEventDispatcher();
  let dialog;
  let settings = null;
  let error = '';
  let saving = false;
  // USDB account: charts found on usdb.animux.de are offered when a processed song is first opened
  let usdb = null;
  let usdbUser = '';
  let usdbPassword = '';
  let usdbError = '';
  let usdbBusy = false;

  onMount(async () => {
    dialog.showModal();
    try { settings = await getSongSettings(); }
    catch (e) { error = e.message; }
    try { usdb = await getUsdbAccount(); usdbUser = usdb.username; }
    catch (e) { usdbError = e.message; }
  });

  async function saveUsdb(username, password) {
    usdbBusy = true;
    usdbError = '';
    try {
      usdb = await setUsdbAccount(username, password);
      usdbPassword = '';
    } catch (e) { usdbError = e.message.replace(/^API error \d+: /, ''); }
    finally { usdbBusy = false; }
  }

  async function save() {
    saving = true;
    error = '';
    try {
      await saveSongSettings(settings);
      songSettingsRevision.update(revision => revision + 1);
      dialog.close();
    } catch (e) { error = e.message; }
    finally { saving = false; }
  }
</script>

<dialog bind:this={dialog} on:close={() => dispatch('close')} aria-labelledby="app-settings-title">
  <h2 id="app-settings-title">Settings</h2>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if settings}
    <form on:submit|preventDefault={save}>
      <label>Songs library folder <input value={settings.folder} readonly placeholder="Choose a folder in Song library" /></label>
      <label>Preferred video quality
        <select bind:value={settings.video_height}>
          <option value={360}>360p</option>
          <option value={480}>480p</option>
          <option value={720}>720p</option>
          <option value={1080}>1080p</option>
        </select>
      </label>
      <label>Audio format
        <select bind:value={settings.audio_format}>
          <option value="mp3">MP3</option>
          <option value="ogg">Ogg Vorbis</option>
        </select>
      </label>
      <div class="actions">
        <button type="button" on:click={() => dialog.close()}>Cancel</button>
        <button disabled={saving}>Save settings</button>
      </div>
    </form>
  {:else}
    <button on:click={() => dialog.close()}>Close</button>
  {/if}
  {#if usdb}
    <form class="usdb" on:submit|preventDefault={() => saveUsdb(usdbUser.trim(), usdbPassword)}>
      <h3>USDB account</h3>
      <small>Looks the song up on usdb.animux.de
        the first time a processed song opens in the editor, and offers its chart.</small>
      {#if usdbError}<p role="alert">{usdbError}</p>{/if}
      {#if usdb.configured}
        <div class="signed-in">
          <span>Signed in as <strong>{usdb.username}</strong></span>
          <button type="button" disabled={usdbBusy} on:click={() => saveUsdb('', '')}>Sign out</button>
        </div>
      {:else}
        <label>Username <input bind:value={usdbUser} autocomplete="username" /></label>
        <label>Password <input type="password" bind:value={usdbPassword} autocomplete="current-password" /></label>
        <div class="actions">
          <button disabled={usdbBusy || !usdbUser.trim() || !usdbPassword}>{usdbBusy ? 'Signing in…' : 'Sign in to USDB'}</button>
        </div>
      {/if}
    </form>
  {/if}
</dialog>

<style>
  dialog { width: min(28rem, calc(100vw - 3rem)); padding: 1.25rem; border: 1px solid #364153; border-radius: 10px; background: #161b22; color: #e2e8f0; }
  dialog::backdrop { background: #000a; }
  h2 { margin: 0 0 1rem; }
  form, label { display: grid; gap: .55rem; }
  input, select, button { font: inherit; color: inherit; padding: .45rem .65rem; background: #21262d; border: 1px solid #485565; border-radius: 5px; }
  input, select { background: #0d1117; }
  button { cursor: pointer; }
  .actions { display: flex; justify-content: flex-end; gap: .5rem; margin-top: .5rem; }
  p { color: #ffaba2; }
  .usdb { margin-top: 1.25rem; padding-top: 1rem; border-top: 1px solid #364153; }
  h3 { margin: 0; font-size: 1rem; }
  small { color: #94a3b8; }
  .signed-in { display: flex; align-items: center; justify-content: space-between; gap: .5rem; }
</style>
