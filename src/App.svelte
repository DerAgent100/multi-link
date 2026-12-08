<script lang="ts">
  import { slideIn } from './lib/motion';
  import { onMount } from 'svelte';
  import { app, init } from './lib/stores.svelte';
  import { t } from './lib/i18n/index.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Dashboard from './routes/Dashboard.svelte';
  import Game from './routes/Game.svelte';
  import DestinyArea from './routes/destiny/DestinyArea.svelte';
  import MinecraftArea from './routes/minecraft/MinecraftArea.svelte';
  import Stats from './routes/Stats.svelte';
  import Friends from './routes/Friends.svelte';
  import News from './routes/News.svelte';
  import Settings from './routes/Settings.svelte';
  import Setup from './routes/Setup.svelte';

  let error = $state('');

  onMount(() => {
    init().catch((e) => (error = String(e)));
  });
</script>

{#if error}
  <div class="empty">{t('app.error')}: {error}</div>
{:else if !app.ready || !app.settings}
  <div class="loading"><span class="logo">MULTI LINK</span></div>
{:else if !app.settings.setup_done}
  <Setup />
{:else}
  <div class="shell">
    <Sidebar />
    <main class="scroll">
      {#key app.page + (app.game ?? '')}
        <div class="page" in:slideIn>
        {#if app.page === 'dashboard'}<Dashboard />
        {:else if app.page === 'game' && (app.game === 'destiny2' || app.game === 'destiny1')}<DestinyArea />
        {:else if app.page === 'game' && app.game === 'minecraft'}<MinecraftArea />
        {:else if app.page === 'game'}<Game />
        {:else if app.page === 'stats'}<Stats />
        {:else if app.page === 'friends'}<Friends />
        {:else if app.page === 'news'}<News />
        {:else if app.page === 'settings'}<Settings />
        {/if}
        </div>
      {/key}
    </main>
  </div>
{/if}

{#if app.toast}
  <div class="toast" role="status">{app.toast}</div>
{/if}

<style>
  .shell { display: grid; grid-template-columns: 240px 1fr; height: 100%; }
  main { height: 100%; position: relative; }
  .page { height: 100%; }
  .loading { height: 100%; display: grid; place-items: center; }
  .logo { font-family: var(--font-head); font-weight: 700; font-size: 32px; color: var(--accent); letter-spacing: .04em; }
  .toast {
    position: fixed; bottom: 24px; left: 50%; transform: translateX(-50%);
    background: var(--card-2); border: 1px solid var(--accent); color: var(--text-strong);
    padding: 12px 20px; border-radius: 10px; font-size: 16px; z-index: 50; max-width: 70vw;
  }
</style>
