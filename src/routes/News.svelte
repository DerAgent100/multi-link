<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type NewsItem } from '../lib/api';
  import { enabledGames, gameById, toast } from '../lib/stores.svelte';
  import { t, ago } from '../lib/i18n/index.svelte';

  let filter = $state<string | null>(null);
  let news = $state<NewsItem[]>([]);
  let busy = $state(false);

  async function load() {
    news = await api.getNews(filter, 60);
  }
  onMount(load);

  async function refresh() {
    busy = true;
    try {
      const n = await api.refreshNews();
      toast(t('news.new_count', { n }));
      await load();
    } catch (e) { toast(String(e)); }
    busy = false;
  }

  const withNews = $derived(enabledGames().filter((g) => g.id !== 'destiny1'));
</script>

<div class="page">
  <header class="row">
    <h1>{t('nav.news')}</h1>
    <button class="btn2" disabled={busy} onclick={refresh}>{busy ? t('loading') : t('news.refresh')}</button>
  </header>

  <div class="filters">
    <button class="btn2" class:active={filter === null} onclick={() => { filter = null; load(); }}>{t('news.all')}</button>
    {#each withNews as g}
      <button class="btn2" class:active={filter === g.id} onclick={() => { filter = g.id; load(); }}>{g.name}</button>
    {/each}
  </div>

  <div class="list">
    {#each news as n (n.gid)}
      {@const g = gameById(n.game)}
      <button class="card item" style:--c={g?.color} onclick={() => api.openUrl(n.url)}>
        <div class="row"><span class="lbl game">{g?.name} · {n.feed}</span><span class="lbl">{ago(n.date)}</span></div>
        <strong>{n.title}</strong>
        {#if n.summary}<p class="hint">{n.summary}</p>{/if}
      </button>
    {:else}
      <p class="empty">{t('news.empty')}</p>
    {/each}
  </div>
</div>

<style>
  .page { padding: 28px 32px; display: flex; flex-direction: column; gap: 18px; }
  .filters { display: flex; flex-wrap: wrap; gap: 8px; }
  .list { display: grid; grid-template-columns: repeat(auto-fill, minmax(380px, 1fr)); gap: 14px; }
  .item { text-align: left; display: flex; flex-direction: column; gap: 8px; border-left: 3px solid var(--c); }
  .item:hover { border-color: var(--c); }
  .item strong { color: var(--text-strong); font-size: 18px; font-weight: 600; }
  .game { color: var(--c); }
</style>
