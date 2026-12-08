<script lang="ts">
  /** Rahmen für Minecraft: Unterseiten-Navigation (Spalte oder Ausklapp-Menü, wie Destiny) + Inhalt */
  import { onMount } from 'svelte';
  import { slideIn } from '../../lib/motion';
  import { app, saveSettings } from '../../lib/stores.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { mc, initMinecraft, type McPage } from '../../lib/minecraft/store.svelte';
  import Accounts from './Accounts.svelte';
  import Instances from './Instances.svelte';
  import McSettings from './McSettings.svelte';
  import Discover from './Discover.svelte';
  import Servers from './Servers.svelte';
  import ToolsTab from '../../lib/components/ToolsTab.svelte';
  import { TOOLS } from '../../lib/tools';

  const pages: { id: McPage; icon: string }[] = [
    { id: 'instances', icon: '▣' },
    { id: 'discover', icon: '✦' },
    { id: 'servers', icon: '⬢' },
    { id: 'tools', icon: '⚒' },
    { id: 'settings', icon: '✎' },
  ];
  const s = $derived(app.settings!);
  const flyout = $derived(s.destiny_nav === 'flyout');

  onMount(() => {
    initMinecraft().catch((e) => (mc.error = String(e)));
  });

  function setPage(p: McPage) {
    mc.page = p;
    if (!s.destiny_nav_pinned) mc.flyoutOpen = false;
  }
  function toggleMode() {
    saveSettings({ ...s, destiny_nav: flyout ? 'column' : 'flyout' });
  }
  function togglePin() {
    saveSettings({ ...s, destiny_nav_pinned: !s.destiny_nav_pinned });
  }
</script>

{#snippet navList()}
  {#each pages as p}
    <button class="snav" class:act={mc.page === p.id} onclick={() => setPage(p.id)}>
      <span class="ic">{p.icon}</span>{t('mcp.' + p.id)}
    </button>
  {/each}
{/snippet}

<div class="area">
  {#if !flyout}
    <aside class="sub">
      <div class="head">
        <div class="row"><span class="g">Minecraft</span><button class="mini" title={t('dn.to_flyout')} onclick={toggleMode}>⇤</button></div>
        <Accounts />
      </div>
      {@render navList()}
    </aside>
  {:else}
    <div class="flyhandle">
      <button class="handle" onclick={() => (mc.flyoutOpen = !mc.flyoutOpen)} aria-expanded={mc.flyoutOpen}>
        ☰ {t('mcp.' + mc.page)}
      </button>
      {#if mc.flyoutOpen || s.destiny_nav_pinned}
        <div class="fly" role="menu">
          <Accounts />
          {@render navList()}
          <div class="flyfoot">
            <button class="mini" onclick={togglePin}>📌 {s.destiny_nav_pinned ? t('dn.unpin') : t('dn.pin')}</button>
            <button class="mini" onclick={toggleMode}>⇥ {t('dn.to_column')}</button>
          </div>
        </div>
      {/if}
    </div>
  {/if}

  <section class="content" class:pad={flyout}>
    {#if mc.error}<div class="banner">{mc.error}</div>{/if}
    {#key mc.page}
      <div class="pg" in:slideIn={{ y: 8, duration: 200 }}>
        {#if mc.page === 'instances'}<Instances />
        {:else if mc.page === 'discover'}<Discover />
        {:else if mc.page === 'servers'}<Servers />
        {:else if mc.page === 'tools'}<div class="tools scroll"><h1>{t('mcp.tools')}</h1><ToolsTab set={TOOLS.minecraft} /></div>
        {:else if mc.page === 'settings'}<McSettings />
        {/if}
      </div>
    {/key}
  </section>
</div>

<style>
  .area { display: flex; height: 100%; position: relative; }
  .pg { height: 100%; }
  .sub { width: 200px; flex: none; background: #0c0f1d; border-right: 1px solid #1a1e38; padding: 18px 10px; display: flex; flex-direction: column; gap: 2px; }
  .head { padding: 0 2px 12px; display: flex; flex-direction: column; gap: 10px; }
  .row { display: flex; align-items: center; justify-content: space-between; padding: 0 4px; }
  .g { font-family: var(--font-head); font-weight: 700; font-size: 20px; color: var(--text-strong); }
  .snav { display: flex; align-items: center; gap: 10px; width: 100%; text-align: left; border-radius: 8px; color: var(--muted); padding: 9px 12px; font-size: 15px; border: 1px solid transparent; }
  .snav:hover { color: var(--text-strong); }
  .snav.act { background: #161b3a; color: var(--text-strong); border-color: #2b3570; }
  .ic { width: 16px; text-align: center; color: #6f76a8; }
  .snav.act .ic { color: #6fbf3f; }
  .tools { height: 100%; padding: 22px 26px; }
  .tools h1 { font-size: 32px; margin-bottom: 14px; }
  .mini { font-size: 13px; color: var(--muted); padding: 2px 6px; border-radius: 6px; }
  .mini:hover { color: var(--text-strong); background: rgba(255, 255, 255, .05); }
  .content { flex: 1; min-width: 0; height: 100%; position: relative; overflow: hidden; }
  .content.pad { padding-top: 52px; }
  .flyhandle { position: absolute; left: 12px; top: 10px; z-index: 20; }
  .handle { background: var(--card); border: 1px solid #3b4785; border-radius: 10px; padding: 7px 12px; font-size: 15px; color: var(--text-strong); }
  .fly { position: absolute; left: 0; top: 44px; width: 240px; background: var(--card); border: 1px solid #3b4785; border-radius: 12px; padding: 8px; display: flex; flex-direction: column; gap: 4px; box-shadow: 0 16px 40px rgba(0, 0, 0, .5); }
  .flyfoot { display: flex; justify-content: space-between; border-top: 1px solid var(--line); padding-top: 6px; margin-top: 4px; }
  .banner { background: rgba(239, 68, 68, .12); border-bottom: 1px solid #ef4444; padding: 8px 20px; font-size: 15px; color: var(--text-strong); }
</style>
