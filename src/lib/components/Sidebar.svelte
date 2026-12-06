<script lang="ts">
  import { app, go, enabledGames } from '../stores.svelte';
  import { t } from '../i18n/index.svelte';

  const main = [
    { page: 'dashboard', icon: '⌂', key: 'nav.dashboard' },
    { page: 'stats', icon: '▤', key: 'nav.stats' },
    { page: 'friends', icon: '◉', key: 'nav.friends' },
    { page: 'news', icon: '▦', key: 'nav.news' },
  ] as const;
</script>

<nav class="side">
  <div class="logo">MULTI LINK</div>
  {#each main as item}
    <button class="nav" class:act={app.page === item.page} onclick={() => go(item.page)}>
      <span class="ic">{item.icon}</span>{t(item.key)}
    </button>
  {/each}

  <div class="sec">{t('nav.games')}</div>
  <div class="games scroll">
    {#each enabledGames() as g (g.id)}
      <button class="nav" class:act={app.page === 'game' && app.game === g.id} onclick={() => go('game', g.id)}>
        <span class="dot" style:background={g.color}></span>
        <span class="name">{g.name}</span>
        {#if g.running}<span class="live">LIVE</span>{/if}
      </button>
    {/each}
  </div>

  <button class="nav" class:act={app.page === 'settings'} onclick={() => go('settings')}>
    <span class="ic">⚙</span>{t('nav.settings')}
  </button>
</nav>

<style>
  .side {
    background: var(--side); border-right: 1px solid #1a1e38; padding: 18px 12px;
    display: flex; flex-direction: column; gap: 2px; height: 100%; min-height: 0;
  }
  .logo { font-family: var(--font-head); font-weight: 700; font-size: 26px; padding: 2px 12px 18px; color: var(--accent); letter-spacing: .03em; }
  .nav {
    display: flex; align-items: center; gap: 10px; width: 100%; text-align: left;
    border-radius: 8px; color: var(--muted); padding: 9px 12px; font-size: 16px;
  }
  .nav:hover { color: var(--text-strong); background: rgba(255, 255, 255, .03); }
  .nav.act { background: rgba(34, 211, 238, .12); color: var(--text-strong); box-shadow: inset 3px 0 0 var(--accent); }
  .ic { width: 18px; text-align: center; }
  .sec { color: var(--muted); font-size: 12px; text-transform: uppercase; letter-spacing: .1em; padding: 18px 12px 6px; font-weight: 600; }
  .games { flex: 1; min-height: 0; }
  .name { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .live { font-family: var(--font-num); font-size: 10px; color: var(--action-text); background: var(--action); border-radius: 4px; padding: 1px 5px; }
</style>
