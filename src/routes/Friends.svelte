<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type Friend, type SteamFriend } from '../lib/api';
  import { app, openSettings, toast } from '../lib/stores.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { errText } from '../lib/errors';

  let local = $state<Friend[]>([]);
  let steam = $state<SteamFriend[]>([]);
  let busy = $state(false);
  let error = $state('');
  let editing = $state<Friend | null>(null);

  const steamReady = $derived(!!app.secrets.steam_api_key && !!app.settings?.steam_id);
  const squads = $derived([...new Set(local.map((f) => f.squad || t('friends.no_squad')))]);
  const noteFor = (steamid: string) => local.find((f) => f.steamid === steamid);

  async function load() {
    const r = await api.listFriends();
    local = r.local;
    steam = r.steam;
  }
  onMount(async () => {
    await load();
    if (steamReady && steam.length === 0) refreshSteam();
  });

  async function refreshSteam() {
    busy = true;
    error = '';
    try { steam = await api.refreshSteamFriends(); } catch (e) { error = errText(e); }
    busy = false;
  }

  function newFriend(from?: SteamFriend) {
    const existing = from ? noteFor(from.steamid) : undefined;
    editing = existing ? { ...existing } : { id: 0, name: from?.name ?? '', steamid: from?.steamid ?? '', note: '', squad: '' };
  }
  async function save() {
    if (!editing) return;
    try {
      await api.saveFriend(editing);
      editing = null;
      await load();
      toast(t('saved'));
    } catch (e) { toast(errText(e)); }
  }
  async function remove(id: number) {
    await api.deleteFriend(id);
    editing = null;
    await load();
  }
</script>

<div class="page">
  <header class="row">
    <h1>{t('nav.friends')}</h1>
    <div class="row">
      <button class="btn2" onclick={() => newFriend()}>+ {t('friends.add')}</button>
      {#if steamReady}<button class="btn2" disabled={busy} onclick={refreshSteam}>{busy ? t('loading') : t('friends.refresh')}</button>{/if}
    </div>
  </header>

  {#if editing}
    <div class="card edit">
      <h3>{editing.id ? t('friends.edit') : t('friends.add')}</h3>
      <div class="form">
        <label><span class="lbl">{t('friends.name')}</span><input class="inp" bind:value={editing.name} /></label>
        <label><span class="lbl">{t('friends.squad')}</span><input class="inp" bind:value={editing.squad} placeholder={t('friends.squad_ph')} /></label>
        <label class="wide"><span class="lbl">{t('friends.note')}</span><input class="inp" bind:value={editing.note} placeholder={t('friends.note_ph')} /></label>
      </div>
      <div class="row end">
        {#if editing.id}<button class="btn2" onclick={() => remove(editing!.id)}>{t('delete')}</button>{/if}
        <button class="btn2" onclick={() => (editing = null)}>{t('cancel')}</button>
        <button class="btn" onclick={save}>{t('save')}</button>
      </div>
    </div>
  {/if}

  <div class="grid2">
    <div class="card">
      <h3>Steam</h3>
      {#if !steamReady}
        <p class="hint">{t('friends.steam_setup')}</p>
        <button class="btn2 mt" onclick={() => openSettings('accounts')}>{t('game.connect')}</button>
      {:else}
        {#if error}<p class="warn">{error}</p>{/if}
        {#each steam as f (f.steamid)}
          {@const n = noteFor(f.steamid)}
          <button class="frow" onclick={() => newFriend(f)}>
            {#if f.avatar}<img src={f.avatar} alt="" />{/if}
            <span class="who">
              <span class:on={f.online}>{f.name}</span>
              {#if n?.note}<span class="hint small">{n.note}</span>{/if}
            </span>
            <span class="lbl">{f.game || (f.online ? t('friends.online') : t('friends.offline'))}</span>
            <span class="dot" style:background={f.game ? 'var(--accent)' : f.online ? 'var(--ok)' : '#3a4070'}></span>
          </button>
        {:else}
          <p class="hint">{busy ? t('loading') : t('friends.none')}</p>
        {/each}
      {/if}
    </div>

    <div class="card">
      <h3>{t('friends.squads')}</h3>
      {#each squads as sq}
        <div class="lbl sq">{sq}</div>
        {#each local.filter((f) => (f.squad || t('friends.no_squad')) === sq) as f (f.id)}
          <button class="frow" onclick={() => (editing = { ...f })}>
            <span class="who"><span>{f.name}</span>{#if f.note}<span class="hint small">{f.note}</span>{/if}</span>
            {#if f.steamid}<span class="lbl">Steam</span>{/if}
          </button>
        {/each}
      {:else}
        <p class="hint">{t('friends.local_empty')}</p>
      {/each}
    </div>
  </div>
</div>

<style>
  .page { padding: 28px 32px; display: flex; flex-direction: column; gap: 18px; }
  .frow { display: flex; align-items: center; gap: 12px; width: 100%; padding: 9px 4px; border-bottom: 1px solid var(--line-soft); text-align: left; }
  .frow:hover { background: rgba(255, 255, 255, .02); }
  .frow img { width: 32px; height: 32px; border-radius: 6px; }
  .who { flex: 1; display: flex; flex-direction: column; }
  .on { color: var(--text-strong); }
  .small { font-size: 13px; }
  .sq { margin-top: 12px; color: var(--accent); }
  .form { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; margin-bottom: 14px; }
  .form label { display: flex; flex-direction: column; gap: 6px; }
  .wide { grid-column: 1 / -1; }
  .end { justify-content: flex-end; }
  .edit { border-color: var(--accent); }
  .mt { margin-top: 12px; }
</style>
