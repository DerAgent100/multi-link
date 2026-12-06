<script lang="ts">
  import { onMount } from 'svelte';
  import { api, fmtDuration, fmtHours, type Stats } from '../lib/api';
  import { app, go, enabledGames } from '../lib/stores.svelte';
  import { t, ago } from '../lib/i18n/index.svelte';
  import { errText } from '../lib/errors';
  import WeekChart from '../lib/components/WeekChart.svelte';

  let stats = $state<Record<string, Stats | null>>({});
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);

  const total = $derived(app.games.reduce((s, g) => s + g.playtime_total, 0));
  const ranking = $derived([...enabledGames()].sort((a, b) => b.playtime_total - a.playtime_total));
  const maxTotal = $derived(Math.max(1, ...ranking.map((g) => g.playtime_total)));

  onMount(async () => {
    for (const g of enabledGames()) stats[g.id] = await api.getStats(g.id);
  });

  async function refreshAll() {
    busy = true;
    errors = {};
    for (const g of enabledGames().filter((g) => ['bungie', 'bungie_d1', 'wargaming'].includes(g.stats))) {
      try { stats[g.id] = await api.refreshStats(g.id); } catch (e) { errors[g.id] = errText(e); }
    }
    busy = false;
  }
</script>

<div class="page">
  <header class="row">
    <div>
      <h1>{t('nav.stats')}</h1>
      <p class="hint">{t('stats.total', { time: fmtHours(total) })}</p>
    </div>
    <button class="btn2" disabled={busy} onclick={refreshAll}>{busy ? t('loading') : t('stats.refresh_all')}</button>
  </header>

  <div class="grid2">
    <div class="card">
      <h3>{t('stats.by_game')}</h3>
      {#each ranking as g}
        <button class="bar-row" onclick={() => go('game', g.id)}>
          <span class="name">{g.name}</span>
          <span class="track"><span class="fill" style:width="{(g.playtime_total / maxTotal) * 100}%" style:background={g.color}></span></span>
          <span class="num">{fmtDuration(g.playtime_total)}</span>
        </button>
      {/each}
    </div>
    <div class="card">
      <h3>{t('dash.week')}</h3>
      <WeekChart />
    </div>
  </div>

  <div class="card">
    <h3>{t('stats.overview')}</h3>
    <table>
      <thead><tr><th>{t('stats.game')}</th><th>{t('stats.main')}</th><th>{t('stats.second')}</th><th>{t('game.today')}</th><th>{t('stats.updated_col')}</th></tr></thead>
      <tbody>
        {#each enabledGames() as g}
          {@const s = stats[g.id]}
          <tr onclick={() => go('game', g.id)}>
            <td><span class="dot" style:background={g.color}></span>&nbsp; {g.name}</td>
            {#if s}
              <td>{t('kpi.' + s.kpis[0]?.key)}: <span class="num">{s.kpis[0]?.value}</span></td>
              <td>{t('kpi.' + s.kpis[1]?.key)}: <span class="num">{s.kpis[1]?.value}</span></td>
            {:else}
              <td colspan="2" class="hint">{errors[g.id] ?? (g.stats === 'none' ? t('stats.only_playtime') : g.stats === 'warthunder' || g.stats === 'vrchat' ? t('stats.live_only') : '–')}</td>
            {/if}
            <td class="num">{fmtDuration(g.playtime_today)}</td>
            <td class="hint">{s ? ago(s.ts) : '–'}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .page { padding: 28px 32px; display: flex; flex-direction: column; gap: 20px; }
  header p { margin-top: 8px; }
  .bar-row { display: grid; grid-template-columns: 150px 1fr 110px; gap: 12px; align-items: center; width: 100%; padding: 7px 0; text-align: left; }
  .bar-row:hover .name { color: var(--text-strong); }
  .track { height: 10px; background: var(--line-soft); border-radius: 5px; overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 5px; }
  .bar-row .num { font-size: 13px; text-align: right; }
  table { width: 100%; border-collapse: collapse; font-size: 15px; }
  th, td { padding: 11px 10px; text-align: left; border-bottom: 1px solid var(--line-soft); }
  th { font-size: 12px; letter-spacing: .1em; text-transform: uppercase; color: var(--muted); font-weight: 600; }
  tbody tr { cursor: pointer; }
  tbody tr:hover { background: rgba(255, 255, 255, .02); }
  td.num, td .num { font-size: 14px; }
</style>
