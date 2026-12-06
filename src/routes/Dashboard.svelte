<script lang="ts">
  import { onMount } from 'svelte';
  import { api, fmtDuration, fmtHours, type NewsItem, type Stats, type SteamFriend } from '../lib/api';
  import { app, go, enabledGames, gameById } from '../lib/stores.svelte';
  import { t, ago } from '../lib/i18n/index.svelte';
  import WeekChart from '../lib/components/WeekChart.svelte';

  let stats = $state<Record<string, Stats | null>>({});
  let news = $state<NewsItem[]>([]);
  let online = $state<SteamFriend[]>([]);

  const todayTotal = $derived(app.games.reduce((s, g) => s + g.playtime_today, 0));
  const lastPlayed = $derived(
    [...app.games].filter((g) => g.installed && g.enabled).sort((a, b) => b.playtime_today - a.playtime_today || b.playtime_total - a.playtime_total)[0],
  );

  onMount(async () => {
    const list = enabledGames();
    const entries = await Promise.all(list.map(async (g) => [g.id, await api.getStats(g.id)] as const));
    stats = Object.fromEntries(entries);
    news = await api.getNews(null, 5);
    const f = await api.listFriends();
    online = f.steam.filter((s) => s.online);
  });

  function mainValue(id: string): { label: string; value: string } {
    const g = gameById(id)!;
    const s = stats[id];
    if (s && s.kpis.length) return { label: t('kpi.' + s.kpis[0].key), value: s.kpis[0].value };
    if (g.running) return { label: t('game.status'), value: 'LIVE' };
    return { label: t('game.playtime'), value: fmtHours(g.playtime_total) };
  }
</script>

<div class="page">
  <header class="row">
    <div>
      <h1>{t('dash.welcome')}</h1>
      <p class="hint">
        {t('dash.today', { time: fmtDuration(todayTotal) })} Â· {t('dash.friends_online', { n: online.length })}
        {#if app.live.running}Â· <span class="ok">{t('dash.playing', { game: gameById(app.live.running)?.name ?? '' })}</span>{/if}
      </p>
    </div>
    {#if lastPlayed}
      <button class="btn" onclick={() => api.launchGame(lastPlayed.id)}>â–¶ {t('dash.start', { game: lastPlayed.name })}</button>
    {/if}
  </header>

  <div class="layout">
    <div class="stack">
      <div class="games">
        {#each enabledGames() as g (g.id)}
          {@const v = mainValue(g.id)}
          <button class="gcard" style:--c={g.color} onclick={() => go('game', g.id)}>
            <div class="row"><span class="gname">{g.name}</span>{#if g.running}<span class="live">LIVE</span>{/if}</div>
            <span class="lbl">{v.label}</span>
            <span class="big">{v.value}</span>
            <span class="lbl">{g.installed ? t('game.installed_via', { src: g.source ?? '' }) : t('game.not_installed')}</span>
          </button>
        {/each}
      </div>
      <div class="card">
        <h3>{t('dash.week')}</h3>
        <WeekChart />
      </div>
    </div>

    <div class="stack">
      <div class="card">
        <h3>{t('dash.online')}</h3>
        {#each online.slice(0, 6) as f}
          <div class="line row"><span><span class="dot" style:background="var(--ok)"></span>&nbsp; {f.name}</span><span class="lbl">{f.game || t('friends.online')}</span></div>
        {:else}
          <p class="hint">{t('dash.no_friends')}</p>
        {/each}
      </div>
      <div class="card">
        <h3>{t('dash.news')}</h3>
        {#each news as n}
          {@const name = gameById(n.game)?.name ?? ''}
          <button class="line news" onclick={() => api.openUrl(n.url)}>
            <span>{n.title.toLowerCase().includes(name.toLowerCase()) ? n.title : `${name}: ${n.title}`}</span>
            <span class="lbl">{ago(n.date)}</span>
          </button>
        {:else}
          <p class="hint">{t('news.empty')}</p>
        {/each}
      </div>
    </div>
  </div>
</div>

<style>
  .page { padding: 28px 32px; display: flex; flex-direction: column; gap: 24px; }
  header p { margin-top: 8px; }
  .layout { display: grid; grid-template-columns: 1fr 320px; gap: 20px; align-items: start; }
  .games { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 14px; }
  .gcard {
    background: var(--card-2); border: 1px solid #262c5a; border-radius: var(--radius); padding: 14px 16px;
    display: flex; flex-direction: column; gap: 4px; text-align: left; border-top: 3px solid var(--c);
  }
  .gcard:hover { border-color: var(--c); }
  .gname { font-family: var(--font-head); font-weight: 700; font-size: 19px; color: var(--text-strong); }
  .big { font-family: var(--font-head); font-weight: 700; font-size: 28px; color: var(--c); margin-bottom: 2px; }
  .live { font-family: var(--font-num); font-size: 10px; color: var(--action-text); background: var(--action); border-radius: 4px; padding: 1px 5px; }
  .line { padding: 10px 0; border-bottom: 1px solid #1e2348; font-size: 15px; width: 100%; }
  .line:last-child { border-bottom: 0; }
  .news { display: flex; flex-direction: column; gap: 3px; text-align: left; }
  .news:hover span:first-child { color: var(--text-strong); }
</style>
