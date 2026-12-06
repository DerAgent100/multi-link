<script lang="ts">
  /** Einklappbares Inventar-Seitenpanel im Spiel (Strg+Shift+I) */
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { invoke } from '@tauri-apps/api/core';
  import { api } from '../lib/api';
  import { lang, t } from '../lib/i18n/index.svelte';
  import { dapi } from '../lib/destiny/api';
  import { dst, act, loadInventory, loadLoadouts, loadStatus, matcher } from '../lib/destiny/store.svelte';
  import ItemTile from '../routes/destiny/ItemTile.svelte';
  import ItemDetail from '../routes/destiny/ItemDetail.svelte';
  import { errText } from '../lib/errors';

  let collapsed = $state(false);
  let msg = $state('');
  const ch = $derived(dst.inv?.characters[0]);
  const match = $derived.by(() => { dst.query; dst.tags; dst.inv; return matcher(); });
  const equipped = $derived((dst.inv?.items ?? []).filter((i) => i.owner === ch?.id && i.equipped && (i.item_type === 2 || i.item_type === 3)));
  const carried = $derived((dst.inv?.items ?? []).filter((i) => i.owner === ch?.id && !i.equipped && !i.postmaster && (i.item_type === 2 || i.item_type === 3)).sort((a, b) => a.bucket - b.bucket));
  const pm = $derived((dst.inv?.items ?? []).filter((i) => i.owner === ch?.id && i.postmaster).length);
  const loadouts = $derived(dst.loadouts.filter((l) => l.class_type === ch?.class_type || l.class_type === 3));

  async function refresh(force = false) {
    await loadStatus();
    await loadInventory(2, force);
    await loadLoadouts(2);
  }
  onMount(() => {
    api.getSettings().then((s) => (lang.code = s.language));
    refresh();
    const offs = [listen('invpanel-shown', () => refresh())];
    return () => offs.forEach((p) => p.then((f) => f()));
  });

  async function setCollapsed(c: boolean) {
    collapsed = c;
    await dapi.invpanelCollapse(c);
  }
  async function run(fn: () => Promise<import('../lib/destiny/types').DInventory>, ok: string) {
    const err = await act(fn);
    msg = err ? errText(err) : ok;
    setTimeout(() => (msg = ''), 4000);
  }
</script>

{#if collapsed}
  <button class="tab" onclick={() => setCollapsed(false)} title={t('ip.expand')}>
    {#if ch?.emblem}<img src={ch.emblem} alt="" />{:else}▦{/if}
    <span>◀</span>
  </button>
{:else}
  <div class="panel">
    <div class="row">
      <span class="title">{ch ? `${t('class.' + ch.class_type)} · ◆ ${ch.light}` : 'Destiny 2'}</span>
      <div class="row gap">
        <button class="mini" onclick={() => refresh(true)} title={t('d.refresh')}>⟳</button>
        <button class="mini" onclick={() => setCollapsed(true)} title={t('ip.collapse')}>▶</button>
        <button class="mini" onclick={() => invoke('invpanel_toggle')} title={t('close')}>✕</button>
      </div>
    </div>

    {#if !dst.status?.auth.logged_in}
      <p class="hint">{t('ip.login')}</p>
    {:else if !dst.inv}
      <p class="hint">{dst.error ? errText(dst.error) : t('loading')}</p>
    {:else}
      <input class="search" placeholder={t('d.search_ph')} bind:value={dst.query} spellcheck="false" />
      <div><div class="lbl">{t('ip.equipped')}</div><div class="items">{#each equipped as it (it.id)}<ItemTile item={it} size={44} dim={!match(it)} />{/each}</div></div>
      <div><div class="lbl">{t('ip.carried')} · {carried.length}</div><div class="items">{#each carried as it (it.id)}<ItemTile item={it} size={40} dim={!match(it)} />{/each}</div></div>
      <div class="row start">
        <button class="btn2" disabled={!!dst.busy} onclick={() => run(() => invoke('destiny_vault_unneeded'), t('ip.vaulted'))}>{t('ip.vault_unneeded')}</button>
        <button class="btn2" disabled={!!dst.busy || !pm} onclick={() => run(() => invoke('destiny_pull_postmaster'), t('ip.pulled'))}>{t('ip.postmaster')} ({pm})</button>
      </div>
      <div class="lbl">{t('dp.loadouts')}</div>
      <div class="los">
        {#each loadouts as l (l.id)}
          <div class="row lo"><span>{l.name}</span><button class="btn small" disabled={!!dst.busy} onclick={() => run(() => dapi.applyLoadout(l.id, ch!.id), t('lo.applied', { name: l.name }))}>{t('lo.apply')}</button></div>
        {:else}<p class="hint">{t('lo.empty')}</p>{/each}
      </div>
      <div class="foot">
        {#if dst.busy}<span class="warn">{t('d.busy', { n: dst.busy })}</span>{:else if msg}<span>{msg}</span>{/if}
        <span class="lbl">{t('d.vault')} {dst.inv.vault_used}/{dst.inv.vault_max} · {t('d.postmaster')} {pm}/21</span>
      </div>
    {/if}
  </div>
{/if}

{#if dst.selected}<ItemDetail />{/if}

<style>
  :global(html), :global(body) { background: transparent !important; user-select: none; }
  .panel {
    position: fixed; inset: 0; background: rgba(11, 13, 23, .92); border: 1px solid rgba(34, 211, 238, .35); border-radius: 12px;
    padding: 14px; display: flex; flex-direction: column; gap: 12px; overflow-y: auto; color: #e4e8f5;
  }
  .title { font-family: var(--font-head); font-weight: 700; font-size: 20px; color: #fff; }
  .gap { gap: 4px; }
  .start { justify-content: flex-start; flex-wrap: wrap; }
  .mini { color: var(--muted); font-size: 15px; padding: 3px 7px; border-radius: 6px; }
  .mini:hover { color: #fff; background: rgba(255, 255, 255, .06); }
  .search { background: var(--bg-deep); border: 1px solid #2a2f58; border-radius: 8px; padding: 7px 12px; font-family: var(--font-num); font-size: 13px; color: #fff; }
  .search:focus { outline: none; border-color: var(--accent); }
  .items { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 6px; }
  .los { display: flex; flex-direction: column; gap: 4px; }
  .lo { padding: 4px 0; color: #fff; }
  .small { font-size: 13px; padding: 5px 10px; }
  .foot { margin-top: auto; display: flex; flex-direction: column; gap: 4px; font-size: 14px; }
  .tab {
    position: fixed; inset: 0; background: rgba(11, 13, 23, .92); border: 1px solid rgba(34, 211, 238, .35); border-radius: 10px;
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; color: var(--accent);
  }
  .tab img { width: 30px; height: 30px; border-radius: 4px; }
</style>
