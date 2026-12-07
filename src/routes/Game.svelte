<script lang="ts">
  import { slideIn } from '../lib/motion';
  import { onMount, onDestroy } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { api, fmtDuration, fmtHours, type Match, type NewsItem, type Stats, type VrcInfo, type WtLive } from '../lib/api';
  import { app, gameById, openSettings, saveSettings, refreshGames, toast } from '../lib/stores.svelte';
  import { t, ago, lang } from '../lib/i18n/index.svelte';
  import { errText, needsSetup } from '../lib/errors';
  import LineChart from '../lib/components/LineChart.svelte';
  import Toggle from '../lib/components/Toggle.svelte';

  // Eingebettete Werkzeuge fremder Seiten (laufen auf deren Seite, brauchen Internet)
  // window: Seite verbietet Einbettung -> eigenes App-Fenster statt iframe
  type ToolSet = { credit: string; host: string; window?: boolean; items: { key: string; url: string }[] };
  const APEX = 'https://apexseasons.online/tools/';
  const TOOLS: Record<string, ToolSet> = {
    warthunder: {
      credit: 'PablitoEssasito',
      host: 'pablitoessasito.github.io',
      items: [
        { key: 'wt_bombing', url: 'https://pablitoessasito.github.io/wt-bombing-calculator/' },
        { key: 'wt_battlepass', url: 'https://pablitoessasito.github.io/wt-battlepass-helper/' },
      ],
    },
    wot: {
      credit: 'Wotlytics',
      host: 'wotlytics.com',
      window: true,
      items: ['search',  'leaderboards',  'tanks',  'tank-stats',  'tank-performance',  'compare/tanks',  'compare/players',  'maps',  'equipment',  'commanders',  'battle-pass',  'tank-economics',  'replays',  'server-stats',  'mechanics/spotting',  'mechanics/gunnery',  'medals',  'patches'].map((k) => ({ key: 'wot_' + k.replace(/[-/]/g, '_'), url: 'https://wotlytics.com/' + k + '/' })),
    },
    r6: {
      credit: 'R6Calls, R6Maps, StratRoulette, r6roulette',
      host: 'r6calls.com, r6maps.com, stratroulette.com, r6roulette.com',
      items: [
        { key: 'r6_calls', url: 'https://r6calls.com/' },
        { key: 'r6_maps', url: 'https://www.r6maps.com/' },
        { key: 'r6_strats', url: 'https://stratroulette.com/' },
        { key: 'r6_roulette', url: 'https://r6roulette.com/' },
      ],
    },
    cod: {
      credit: 'WZStats, WZHUB, TrueGameData, Sym',
      host: 'wzstats.gg, wzhub.gg, truegamedata.com, sym.gg',
      items: [
        { key: 'cod_wzstats', url: 'https://wzstats.gg/' },
        { key: 'cod_camos', url: 'https://wzstats.gg/bo7/camo-tracker' },
        { key: 'cod_wzhub', url: 'https://wzhub.gg/' },
        { key: 'cod_tgd', url: 'https://www.truegamedata.com/' },
        { key: 'cod_sym', url: 'https://sym.gg/' },
      ],
    },
    apex: {
      credit: 'apexseasons.online',
      host: 'apexseasons.online',
      items: [
        'weapon-stats', 'ranked-calculator', 'ranked-split', 'battle-pass-calculator', 'apex-pack-calculator',
        'collection-event-calculator', 'team-comp-builder', 'random-legend-picker', 'ring-damage',
        'reticle-color-picker', 'launch-options-generator',
      ].map((k) => ({ key: 'apex_' + k.replace(/-/g, '_'), url: APEX + k + '/' })),
    },
  };

  const game = $derived(gameById(app.game)!);
  const hasStats = $derived(['bungie', 'bungie_d1', 'wargaming'].includes(game.stats));
  const tabs = $derived([
    'overview',
    ...(hasStats ? ['stats'] : []),
    ...(game.id === 'destiny2' ? ['matches'] : []),
    ...(TOOLS[game.id] ? ['tools'] : []),
    'news',
    'settings',
  ]);

  let stats = $state<Stats | null>(null);
  let history = $state<Stats[]>([]);
  let matches = $state<Match[]>([]);
  let news = $state<NewsItem[]>([]);
  let loading = $state(false);
  let error = $state('');
  let wt = $state<WtLive | null>(null);
  let vrc = $state<VrcInfo | null>(null);
  let chat = $state('');

  const toolSet = $derived(TOOLS[game.id]);
  let toolKey = $state('');
  const tool = $derived(toolSet?.items.find((i) => i.key === toolKey) ?? toolSet?.items[0]);
  let unlisten: UnlistenFn[] = [];

  onMount(async () => {
    news = await api.getNews(game.id, 10);
    if (hasStats) {
      stats = await api.getStats(game.id);
      history = await api.statsHistory(game.id);
      // Daten älter als 30 Minuten automatisch erneuern
      if (!stats || Date.now() / 1000 - stats.ts > 1800) refresh();
    }
    if (game.id === 'warthunder') unlisten.push(await listen<WtLive>('wt-live', (e) => (wt = e.payload)));
    if (game.id === 'vrchat') {
      vrc = await api.vrchatStatus();
      unlisten.push(await listen<VrcInfo>('vrchat-osc', (e) => (vrc = e.payload)));
    }
  });
  onDestroy(() => unlisten.forEach((u) => u()));

  async function refresh() {
    loading = true;
    error = '';
    try {
      stats = await api.refreshStats(game.id);
      history = await api.statsHistory(game.id);
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  async function loadMatches() {
    try {
      matches = await api.getMatches(game.id);
    } catch (e) {
      error = String(e);
    }
  }

  function setTab(tab: string) {
    app.gameTab = tab;
    if (tab === 'matches' && matches.length === 0) loadMatches();
  }

  async function launch() {
    try {
      await api.launchGame(game.id);
      toast(t('game.launching', { game: game.name }));
    } catch (e) {
      toast(errText(e));
    }
  }

  // Verlauf: K/D bzw. Siegquote
  const seriesKey = $derived(game.stats === 'wargaming' ? 'winrate' : 'kd');
  const chartValues = $derived(history.map((h) => h.series?.[seriesKey]).filter((v): v is number => typeof v === 'number'));
  const chartLabels = $derived(
    history.length ? [history[0], history[history.length - 1]].map((h) => new Date(h.ts * 1000).toLocaleDateString(lang.code === 'en' ? 'en-GB' : 'de-DE')) : [],
  );

  // Spiel-Einstellungen
  const s = $derived(app.settings!);
  let pathInput = $state('');
  $effect(() => { pathInput = s.game_paths[game.id] ?? ''; });
  let optsInput = $state('');
  $effect(() => { optsInput = s.launch_options?.[game.id] ?? ''; });
  const optsNote = $derived(
    game.launch_kind === 'steam' ? 'gs.opts_steam' : game.launch_kind === 'url' || game.launch_kind === 'dir' ? 'gs.opts_unsupported' : '',
  );
  async function saveOpts() {
    const opts = { ...(s.launch_options ?? {}) };
    if (optsInput.trim()) opts[game.id] = optsInput.trim(); else delete opts[game.id];
    await saveSettings({ ...s, launch_options: opts });
    toast(t('saved'));
  }

  async function setMode(mode: 'auto' | 'hotkey' | 'off') {
    await saveSettings({ ...s, overlay_mode: { ...s.overlay_mode, [game.id]: mode } });
  }
  async function setEnabled(on: boolean) {
    const all = app.games.map((g) => g.id);
    const current = s.enabled_games.length ? s.enabled_games : all;
    const next = on ? [...new Set([...current, game.id])] : current.filter((id) => id !== game.id);
    await saveSettings({ ...s, enabled_games: next });
    await refreshGames();
  }
  async function savePath() {
    const paths = { ...s.game_paths };
    if (pathInput.trim()) paths[game.id] = pathInput.trim(); else delete paths[game.id];
    await saveSettings({ ...s, game_paths: paths });
    app.games = await api.scanGames();
    toast(t('saved'));
  }
  async function sendChat() {
    try { await api.vrchatChatbox(chat); chat = ''; toast(t('vrc.sent')); } catch (e) { toast(errText(e)); }
  }

  const statusText = $derived.by(() => {
    switch (game.stats) {
      case 'bungie': case 'bungie_d1': return app.secrets.bungie_api_key ? t('game.api_bungie') : t('game.api_missing');
      case 'wargaming': return app.secrets.wargaming_app_id ? t('game.api_wg') : t('game.api_missing');
      case 'warthunder': return t('game.api_wt');
      case 'vrchat': return t('game.api_vrc');
      default: return t('game.api_none');
    }
  });

  function modeName(mode: number): string {
    const names: Record<number, string> = { 2: 'Story', 3: 'Strike', 4: 'Raid', 5: 'PvP', 6: 'Patrol', 7: 'PvE', 10: 'Control', 12: 'Clash', 16: 'Nightfall', 18: 'Strikes', 19: 'Iron Banner', 37: 'Survival', 46: 'Nightfall', 63: 'Gambit', 64: 'PvE Competitive', 69: 'Comp', 82: 'Dungeon', 84: 'Trials' };
    return names[mode] ?? `#${mode}`;
  }
</script>

<div class="banner" style:--c={game.color}>
  <span class="lbl status">{statusText}</span>
  <div class="row">
    <h1>{game.name}</h1>
    <div class="actions">
      {#if hasStats}<button class="btn2" onclick={() => openSettings('accounts')}>{t('game.profile')}</button>{/if}
      <button class="btn" disabled={!game.installed} onclick={launch}>▶ {game.running ? t('game.running') : t('game.play')}</button>
    </div>
  </div>
</div>

<div class="body">
  <div class="tabs">
    {#each tabs as tab}
      <button class="tab" class:act={app.gameTab === tab} onclick={() => setTab(tab)}>{t('gtab.' + tab)}</button>
    {/each}
  </div>

  {#if error}
    <div class="card errbox row">
      <span>{errText(error)}</span>
      {#if needsSetup(error)}<button class="btn2" onclick={() => openSettings('accounts')}>{t('game.connect')}</button>{/if}
    </div>
  {/if}

  {#key app.gameTab}
  <div in:slideIn={{ y: 8, duration: 200 }}>
  {#if app.gameTab === 'overview'}
    <div class="kpis">
      {#if stats}
        {#each stats.kpis.slice(0, 2) as k}
          <div class="card"><div class="lbl">{t('kpi.' + k.key)}</div><div class="num big">{k.value}</div></div>
        {/each}
      {/if}
      <div class="card"><div class="lbl">{t('game.playtime_tracked')}</div><div class="num big">{fmtHours(game.playtime_total)}</div></div>
      <div class="card"><div class="lbl">{t('game.today')}</div><div class="num big">{fmtDuration(game.playtime_today)}</div></div>
    </div>

    <div class="two">
      <div class="card">
        {#if game.id === 'warthunder'}
          <h3>{t('wt.live')}</h3>
          {#if wt?.valid}
            <div class="kpis small">
              <div><div class="lbl">{t('wt.speed')}</div><div class="num big">{Math.round(wt.speed_kmh ?? 0)} km/h</div></div>
              <div><div class="lbl">{t('wt.alt')}</div><div class="num big">{Math.round(wt.altitude_m ?? 0)} m</div></div>
              <div><div class="lbl">{t('wt.vehicle')}</div><div class="num">{wt.vehicle || '–'}</div></div>
            </div>
          {:else}<p class="hint">{t('wt.waiting')}</p>{/if}
        {:else if game.id === 'vrchat'}
          <h3>{t('vrc.title')}</h3>
          {#if vrc?.active}
            <div class="set"><span>{t('vrc.status')}</span>
              {#if vrc.last_msg && Date.now() / 1000 - vrc.last_msg < 15}<span class="ok">● {t('vrc.receiving')}</span>{:else}<span class="hint">{t('vrc.waiting')}</span>{/if}
            </div>
            <div class="set"><span>{t('vrc.ports')}</span><span class="num">OSC {vrc.osc_port} · OSCQuery {vrc.http_port}</span></div>
            <div class="set"><span>{t('vrc.avatar')}</span><span class="num small-t">{vrc.avatar || '–'}</span></div>
            <div class="set"><span>{t('vrc.params')}</span><span class="num">{Object.keys(vrc.params).length}</span></div>
            <div class="set">
              <input class="inp" style="flex:1" maxlength="144" placeholder={t('vrc.chat_ph')} bind:value={chat} onkeydown={(e) => e.key === 'Enter' && chat && sendChat()} />
              <button class="btn2" disabled={!chat} onclick={sendChat}>{t('vrc.send')}</button>
            </div>
          {:else}
            <p class="hint">{vrc?.error || t('vrc.off')}</p>
          {/if}
        {:else if hasStats}
          <h3>{t(seriesKey === 'kd' ? 'chart.kd' : 'chart.winrate')}</h3>
          {#if chartValues.length}
            <LineChart series={[{ values: chartValues, color: 'var(--accent)', label: t('kpi.' + seriesKey) }]} labels={chartLabels} height={150} />
          {:else}<p class="hint">{loading ? t('loading') : t('chart.empty')}</p>{/if}
        {:else}
          <h3>{t('game.limited_title')}</h3>
          <p class="hint">{t('game.limited_text')}</p>
        {/if}
      </div>
      <div class="card">
        <h3>{t('dash.news')}</h3>
        {#each news.slice(0, 4) as n}
          <button class="nline" onclick={() => api.openUrl(n.url)}><span>{n.title}</span><span class="lbl">{ago(n.date)}</span></button>
        {:else}<p class="hint">{t('news.empty')}</p>{/each}
      </div>
    </div>

  {:else if app.gameTab === 'stats'}
    <div class="row">
      <p class="hint">{stats ? t('stats.updated', { when: ago(stats.ts), player: stats.player }) : t('chart.empty')}</p>
      <button class="btn2" disabled={loading} onclick={refresh}>{loading ? t('loading') : t('stats.refresh')}</button>
    </div>
    {#if stats}
      <div class="kpis">
        {#each stats.kpis as k}
          <div class="card"><div class="lbl">{t('kpi.' + k.key)}</div><div class="num big">{k.value}</div></div>
        {/each}
      </div>
    {/if}
    <div class="card">
      <h3>{t('stats.history')}</h3>
      {#if chartValues.length}
        <LineChart series={[{ values: chartValues, color: 'var(--accent)', label: t('kpi.' + seriesKey) }]} labels={chartLabels} height={180} />
      {:else}<p class="hint">{t('chart.empty')}</p>{/if}
    </div>

  {:else if app.gameTab === 'matches'}
    <table>
      <thead><tr><th>{t('m.result')}</th><th>{t('m.mode')}</th><th>K</th><th>T</th><th>A</th><th>K/D</th><th>{t('m.duration')}</th><th>{t('m.when')}</th></tr></thead>
      <tbody>
        {#each matches as m}
          <tr>
            <td class={m.win ? 'ok' : 'warn'}>● {m.win ? t('m.win') : t('m.loss')}</td>
            <td>{modeName(m.mode)}</td>
            <td class="num">{m.kills}</td><td class="num">{m.deaths}</td><td class="num">{m.assists}</td>
            <td class="num">{m.kd.toFixed(2)}</td>
            <td class="num">{fmtDuration(m.duration)}</td>
            <td>{ago(new Date(m.date).getTime() / 1000)}</td>
          </tr>
        {:else}
          <tr><td colspan="8" class="empty">{t('loading')}</td></tr>
        {/each}
      </tbody>
    </table>

  {:else if app.gameTab === 'tools' && toolSet?.window}
    <div class="row tools-head">
      <p class="hint">{t('tool.window_hint', { name: toolSet.credit })}</p>
      <span class="hint">{t('tool.credit', { name: toolSet.credit })}</span>
    </div>
    <div class="tool-grid">
      {#each toolSet.items as it (it.key)}
        <button class="card tool-card" onclick={() => api.openToolWindow(it.url, toolSet.credit + ' – ' + t('tool.' + it.key))}>
          <span>{t('tool.' + it.key)}</span><span class="hint">↗</span>
        </button>
      {/each}
    </div>
    <p class="hint small">{t('tool.offline', { host: toolSet.host })}</p>

  {:else if app.gameTab === 'tools' && toolSet && tool}
    <div class="row tools-head">
      <div class="seg wrap">
        {#each toolSet.items as it (it.key)}
          <button class="btn2" class:active={tool.key === it.key} onclick={() => (toolKey = it.key)}>{t('tool.' + it.key)}</button>
        {/each}
      </div>
      <div class="seg">
        <span class="hint">{t('tool.credit', { name: toolSet.credit })}</span>
        <button class="btn2" onclick={() => api.openUrl(tool.url)}>{t('tool.open')} ↗</button>
      </div>
    </div>
    {#key tool.url}
      <iframe
        class="tool"
        src={tool.url}
        title={t('tool.' + tool.key)}
        sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox"
        referrerpolicy="no-referrer"
      ></iframe>
    {/key}
    <p class="hint small">{t('tool.offline', { host: toolSet.host })}</p>

  {:else if app.gameTab === 'news'}
    <div class="stack">
      {#each news as n}
        <button class="card newscard" onclick={() => api.openUrl(n.url)}>
          <div class="row"><strong>{n.title}</strong><span class="lbl">{ago(n.date)}</span></div>
          <p class="hint">{n.summary}</p>
        </button>
      {:else}<p class="hint">{t('news.empty')}</p>{/each}
    </div>

  {:else if app.gameTab === 'settings'}
    <div class="card">
      <div class="set"><div><div>{t('gs.enabled')}</div><div class="hint">{t('gs.enabled_hint')}</div></div><Toggle checked={game.enabled} onchange={setEnabled} label={t('gs.enabled')} /></div>
      <div class="set">
        <div><div>{t('gs.overlay')}</div><div class="hint">{t('gs.overlay_hint')}</div></div>
        <div class="seg">
          {#each ['auto', 'hotkey', 'off'] as const as m}
            <button class="btn2" class:active={s.overlay_mode[game.id] === m || (!s.overlay_mode[game.id] && m === 'auto')} onclick={() => setMode(m)}>{t('gs.mode_' + m)}</button>
          {/each}
        </div>
      </div>
      <div class="set">
        <div><div>{t('gs.path')}</div><div class="hint">{game.installed ? t('game.installed_via', { src: game.source ?? '' }) : t('game.not_installed')}</div></div>
        <div class="seg"><input class="inp" placeholder="C:\…\Spiel.exe" bind:value={pathInput} /><button class="btn2" onclick={savePath}>{t('save')}</button></div>
      </div>
      <div class="set">
        <div>
          <div>{t('gs.opts')}</div>
          <div class="hint">{t('gs.opts_hint')}</div>
          {#if game.id === 'apex'}<div class="hint">{t('gs.opts_apex')}</div>{/if}
          {#if optsNote}<div class="hint warn">{t(optsNote)}</div>{/if}
        </div>
        <div class="seg">
          <input class="inp" placeholder="-novid -fullscreen" bind:value={optsInput} onkeydown={(e) => e.key === 'Enter' && saveOpts()} />
          <button class="btn2" onclick={saveOpts}>{t('save')}</button>
        </div>
      </div>
    </div>
  {/if}
  </div>
  {/key}
</div>

<style>
  .banner {
    height: 200px; padding: 26px 32px; display: flex; flex-direction: column; justify-content: flex-end; gap: 8px;
    background:
      linear-gradient(0deg, var(--bg) 0%, rgba(11, 13, 23, .35) 70%),
      repeating-linear-gradient(135deg, color-mix(in srgb, var(--c) 18%, #111a30) 0 22px, #141b33 22px 44px);
    border-bottom: 1px solid #1e2240;
  }
  .status { color: var(--accent); }
  .banner h1 { font-size: 48px; }
  .actions { display: flex; gap: 10px; }
  .body { padding: 0 32px 32px; display: flex; flex-direction: column; gap: 18px; }
  .kpis { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 12px; }
  .kpis.small { grid-template-columns: repeat(3, 1fr); }
  .big { font-size: 28px; margin-top: 4px; }
  .two { display: grid; grid-template-columns: 1fr 340px; gap: 16px; align-items: start; }
  .nline { display: flex; flex-direction: column; gap: 3px; text-align: left; width: 100%; padding: 8px 0; border-bottom: 1px solid #1e2348; font-size: 15px; }
  .nline:last-child { border-bottom: 0; }
  .newscard { text-align: left; display: flex; flex-direction: column; gap: 8px; width: 100%; }
  .newscard:hover { border-color: var(--accent); }
  .newscard strong { color: var(--text-strong); font-size: 17px; }
  .errbox { border-color: var(--action); }
  .seg { display: flex; gap: 8px; }
  .seg.wrap { flex-wrap: wrap; flex: 1 1 0; min-width: 0; }
  .tools-head > .seg:last-child { flex: 0 1 auto; max-width: 38%; flex-wrap: wrap; justify-content: flex-end; align-items: center; text-align: right; }
  .hint.warn { color: #f0b23c; margin-top: 4px; }
  .tools-head { align-items: flex-start; gap: 12px; }
  .tool-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 10px; margin: 8px 0; }
  .tool-card { display: flex; justify-content: space-between; align-items: center; padding: 14px 16px; cursor: pointer; text-align: left; color: inherit; font: inherit; }
  .tool-card:hover { border-color: var(--accent); }
  .small-t { font-size: 12px; }
  .tool { width: 100%; height: max(620px, calc(100vh - 330px)); border: 1px solid var(--line); border-radius: var(--radius); background: #fff; }
  .small { font-size: 13px; }
  table { width: 100%; border-collapse: collapse; font-size: 15px; }
  th, td { padding: 10px; text-align: left; border-bottom: 1px solid var(--line-soft); }
  th { font-size: 12px; letter-spacing: .1em; text-transform: uppercase; color: var(--muted); font-weight: 600; }
  td.num { font-size: 14px; }
</style>
