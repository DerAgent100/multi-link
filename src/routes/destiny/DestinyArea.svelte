<script lang="ts">
  import { slideIn } from '../../lib/motion';
  /** Rahmen für Destiny 1/2: Unterseiten-Navigation (Spalte oder Ausklapp-Menü) + Inhalt */
  import { onMount } from 'svelte';
  import { app, go, saveSettings } from '../../lib/stores.svelte';
  import { dst, initDestiny, loadInventory, version, type DPage } from '../../lib/destiny/store.svelte';
  import { t, ago } from '../../lib/i18n/index.svelte';
  import Game from '../Game.svelte';
  import Login from './Login.svelte';
  import Inventory from './Inventory.svelte';
  import Loadouts from './Loadouts.svelte';
  import Optimizer from './Optimizer.svelte';
  import Progress from './Progress.svelte';
  import Vendors from './Vendors.svelte';
  import ItemDetail from './ItemDetail.svelte';

  const pages: { id: DPage; icon: string; d1: boolean }[] = [
    { id: 'overview', icon: '◫', d1: true },
    { id: 'inventory', icon: '▦', d1: true },
    { id: 'loadouts', icon: '⧉', d1: true },
    { id: 'optimizer', icon: '⚙', d1: false },
    { id: 'progress', icon: '▲', d1: false },
    { id: 'vendors', icon: '⛁', d1: false },
  ];
  const v = $derived(version(app.game));
  const s = $derived(app.settings!);
  const flyout = $derived(s.destiny_nav === 'flyout');
  const visiblePages = $derived(pages.filter((p) => v === 2 || p.d1));

  onMount(() => {
    initDestiny(v);
  });

  function setPage(p: DPage) {
    dst.page = p;
    if (!s.destiny_nav_pinned) dst.flyoutOpen = false;
  }
  function setVersion(nv: number) {
    if (nv === v) return;
    if (nv === 1 && !['overview', 'inventory', 'loadouts'].includes(dst.page)) dst.page = 'inventory';
    go('game', nv === 1 ? 'destiny1' : 'destiny2');
  }
  function toggleMode() {
    saveSettings({ ...s, destiny_nav: flyout ? 'column' : 'flyout' });
  }
  function togglePin() {
    saveSettings({ ...s, destiny_nav_pinned: !s.destiny_nav_pinned });
  }
  const needsLogin = $derived(dst.page !== 'overview' && !dst.status?.auth.logged_in);
</script>

{#snippet navList()}
  {#each visiblePages as p}
    <button class="snav" class:act={dst.page === p.id} onclick={() => setPage(p.id)}>
      <span class="ic">{p.icon}</span>{t('dp.' + p.id)}
    </button>
  {/each}
{/snippet}

<div class="area" class:withcol={!flyout}>
  {#if !flyout}
    <aside class="sub">
      <div class="head">
        <div class="row"><span class="g">Destiny</span><button class="mini" title={t('dn.to_flyout')} onclick={toggleMode}>⇤</button></div>
        <div class="seg">
          <button class:on={v === 1} onclick={() => setVersion(1)}>D1</button>
          <button class:on={v === 2} onclick={() => setVersion(2)}>D2</button>
        </div>
      </div>
      {@render navList()}
      <div style="flex:1"></div>
      {#if dst.status?.auth.logged_in}
        <button class="snav" onclick={() => loadInventory(v, true)} disabled={dst.loading}>
          <span class="ic">⟳</span>{dst.loading ? t('loading') : dst.inv ? ago(dst.inv.fetched_at) : t('d.refresh')}
        </button>
      {/if}
    </aside>
  {:else}
    <div class="flyhandle">
      <button class="handle" onclick={() => (dst.flyoutOpen = !dst.flyoutOpen)} aria-expanded={dst.flyoutOpen}>
        ☰ {t('dp.' + dst.page)} <span class="ver">D{v}</span>
      </button>
      {#if dst.flyoutOpen || s.destiny_nav_pinned}
        <div class="fly" role="menu">
          <div class="seg">
            <button class:on={v === 1} onclick={() => setVersion(1)}>D1</button>
            <button class:on={v === 2} onclick={() => setVersion(2)}>D2</button>
          </div>
          {@render navList()}
          <div class="flyfoot">
            <button class="mini" onclick={togglePin}>📌 {s.destiny_nav_pinned ? t('dn.unpin') : t('dn.pin')}</button>
            <button class="mini" onclick={toggleMode}>⇥ {t('dn.to_column')}</button>
          </div>
        </div>
      {/if}
    </div>
  {/if}

  <section class="content scroll" class:pad={flyout}>
    {#if dst.manifest}
      <div class="banner">{t('d.manifest_' + dst.manifest)}</div>
    {/if}
    {#key dst.page}
    <div class="pg" in:slideIn={{ y: 8, duration: 200 }}>
    {#if dst.page === 'overview'}
      <Game />
    {:else if needsLogin}
      <Login />
    {:else if dst.page === 'inventory'}<Inventory />
    {:else if dst.page === 'loadouts'}<Loadouts />
    {:else if dst.page === 'optimizer'}<Optimizer />
    {:else if dst.page === 'progress'}<Progress />
    {:else if dst.page === 'vendors'}<Vendors />
    {/if}
    </div>
    {/key}
  </section>
</div>

{#if dst.selected}
  <ItemDetail />
{/if}

<style>
  .area { display: flex; height: 100%; position: relative; }
  .pg { height: 100%; }
  .sub { width: 190px; flex: none; background: #0c0f1d; border-right: 1px solid #1a1e38; padding: 18px 10px; display: flex; flex-direction: column; gap: 2px; }
  .head { padding: 0 6px 14px; display: flex; flex-direction: column; gap: 8px; }
  .g { font-family: var(--font-head); font-weight: 700; font-size: 20px; color: var(--text-strong); }
  .seg { display: flex; border: 1px solid #2a2f58; border-radius: 8px; overflow: hidden; }
  .seg button { flex: 1; padding: 5px 0; font-size: 14px; color: var(--muted); }
  .seg button.on { background: rgba(34, 211, 238, .14); color: var(--text-strong); }
  .snav { display: flex; align-items: center; gap: 10px; width: 100%; text-align: left; border-radius: 8px; color: var(--muted); padding: 9px 12px; font-size: 15px; border: 1px solid transparent; }
  .snav:hover:not(:disabled) { color: var(--text-strong); }
  .snav.act { background: #161b3a; color: var(--text-strong); border-color: #2b3570; }
  .ic { width: 16px; text-align: center; color: #6f76a8; }
  .snav.act .ic { color: var(--accent); }
  .mini { font-size: 13px; color: var(--muted); padding: 2px 6px; border-radius: 6px; }
  .mini:hover { color: var(--text-strong); background: rgba(255, 255, 255, .05); }
  .content { flex: 1; min-width: 0; height: 100%; position: relative; }
  .content.pad { padding-top: 52px; }
  .flyhandle { position: absolute; left: 12px; top: 10px; z-index: 20; }
  .handle { background: var(--card); border: 1px solid #3b4785; border-radius: 10px; padding: 7px 12px; font-size: 15px; color: var(--text-strong); }
  .ver { font-family: var(--font-num); font-size: 11px; color: var(--accent); margin-left: 6px; }
  .fly { position: absolute; left: 0; top: 44px; width: 220px; background: var(--card); border: 1px solid #3b4785; border-radius: 12px; padding: 8px; display: flex; flex-direction: column; gap: 4px; box-shadow: 0 16px 40px rgba(0, 0, 0, .5); }
  .flyfoot { display: flex; justify-content: space-between; border-top: 1px solid var(--line); padding-top: 6px; margin-top: 4px; }
  .banner { background: rgba(34, 211, 238, .1); border-bottom: 1px solid var(--accent); padding: 8px 20px; font-size: 15px; color: var(--text-strong); }
</style>
