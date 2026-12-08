<script lang="ts">
  /** Server-Details: Kopfzeile (Status, Adresse, Start/Stopp), Kennzahlen, Tabs */
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { api } from '../../lib/api';
  import { t, ago } from '../../lib/i18n/index.svelte';
  import { toast } from '../../lib/stores.svelte';
  import { errText } from '../../lib/errors';
  import Toggle from '../../lib/components/Toggle.svelte';
  import { mcapi, srvapi, LOADER_NAMES, type Backup, type ContentFile, type Players, type ServerInfo, type World } from '../../lib/minecraft/api';
  import { mc, discoverFor, fmtSize, progressText } from '../../lib/minecraft/store.svelte';

  let { srv, reload }: { srv: ServerInfo; reload: () => Promise<void> } = $props();

  type Tab = 'console' | 'players' | 'settings' | 'worlds' | 'backups' | 'mods';
  const TABS: Tab[] = ['console', 'players', 'settings', 'worlds', 'backups', 'mods'];
  let tab = $state<Tab>('console');
  let log = $state<string[]>([]);
  let cmd = $state('');
  let box: HTMLDivElement | undefined = $state();
  let stats = $state<{ cpu: number; ram_mb: number } | null>(null);
  let net = $state<{ lan: string; port: number } | null>(null);
  let wan = $state('');
  let players = $state<Players | null>(null);
  let worlds = $state<World[]>([]);
  let backups = $state<Backup[]>([]);
  let mods = $state<ContentFile[]>([]);
  let sprops = $state<Record<string, string>>({});
  let busy = $state(false);
  let addName = $state('');

  const running = $derived(srv.status === 'online' || srv.status === 'starting');
  const prog = $derived(mc.progress[`srv:${srv.id}`]);
  const installing = $derived(!srv.installed || (prog && !['ready', 'error'].includes(prog.stage)));
  const target = $derived(`server:${srv.id}`);

  async function scroll() {
    await tick();
    box?.scrollTo({ top: box.scrollHeight });
  }
  async function loadTab() {
    try {
      if (tab === 'players') players = await srvapi.players(srv.id);
      if (tab === 'worlds') worlds = await srvapi.worlds(srv.id);
      if (tab === 'backups') backups = await srvapi.backups(srv.id);
      if (tab === 'mods') mods = await mcapi.content(target, 'mods');
      if (tab === 'settings') sprops = await srvapi.properties(srv.id);
    } catch (e) {
      toast(errText(e));
    }
  }
  $effect(() => {
    tab;
    loadTab();
  });

  let un: UnlistenFn[] = [];
  let timer: ReturnType<typeof setInterval>;
  onMount(async () => {
    log = await srvapi.log(srv.id);
    net = await srvapi.net(srv.id).catch(() => null);
    scroll();
    un.push(await listen<{ id: string; line: string }>('srv-log', (e) => {
      if (e.payload.id !== srv.id) return;
      log.push(e.payload.line);
      if (log.length > 3000) log.splice(0, log.length - 3000);
      if (tab === 'console') scroll();
    }));
    un.push(await listen<{ id: string }>('srv-players', (e) => { if (e.payload.id === srv.id && tab === 'players') loadTab(); }));
    un.push(await listen<{ id: string; ok: boolean; ip?: string; error?: string }>('srv-net', (e) => {
      if (e.payload.id !== srv.id) return;
      if (e.payload.ok) wan = e.payload.ip ?? ''; else toast(e.payload.error ?? '');
    }));
    un.push(await listen<{ id: string; ok: boolean; error?: string }>('srv-backup', (e) => {
      if (e.payload.id === srv.id) { toast(e.payload.ok ? t('srv.backup_done') : e.payload.error ?? ''); if (tab === 'backups') loadTab(); }
    }));
    un.push(await listen<{ id: string; report: { installed: string[]; not_found: string[] } }>('mc-deps', (e) => {
      if (e.payload.id !== `srv:${srv.id}`) return;
      if (e.payload.report.installed.length) toast(t('mc.deps_installed', { list: e.payload.report.installed.join(', ') }));
      if (e.payload.report.not_found.length) toast(t('mc.deps_not_found', { list: e.payload.report.not_found.join(', ') }));
    }));
    timer = setInterval(async () => {
      if (running) stats = await srvapi.stats(srv.id).catch(() => null);
    }, 4000);
  });
  onDestroy(() => { un.forEach((f) => f()); clearInterval(timer); });

  async function act(f: () => Promise<unknown>, ok?: string) {
    busy = true;
    try {
      await f();
      if (ok) toast(ok);
      await reload();
      await loadTab();
    } catch (e) {
      toast(errText(e));
    } finally {
      busy = false;
    }
  }
  async function start() {
    if (srv.status === 'starting') return;
    log = [];
    await act(() => srvapi.start(srv.id));
  }
  async function send() {
    if (!cmd.trim()) return;
    const c = cmd;
    cmd = '';
    log.push(`> ${c}`);
    scroll();
    try { await srvapi.send(srv.id, c); } catch (e) { toast(errText(e)); }
  }
  async function quick(c: string) {
    try { await srvapi.send(srv.id, c); toast(t('srv.sent', { cmd: c })); setTimeout(loadTab, 800); } catch (e) { toast(errText(e)); }
  }
  async function upnp() {
    try { wan = await srvapi.upnp(srv.id); toast(t('srv.upnp_ok')); } catch (e) { toast(errText(e)); }
  }
  function copy(text: string) {
    navigator.clipboard?.writeText(text).then(() => toast(t('mc.copied')));
  }
  function dur(s: number) {
    const m = Math.floor(s / 60);
    return `${Math.floor(m / 60)}:${String(m % 60).padStart(2, '0')}`;
  }
  const lvl = (l: string) => (/\/ERROR\]|\bERROR\b|Exception/.test(l) ? 'e' : /\/WARN\]|\bWARN\b/.test(l) ? 'w' : l.startsWith('> ') ? 'c' : / joined the game| left the game/.test(l) ? 'p' : '');

  // ---------- Einstellungen (server.properties als Formular) ----------
  type Field = { key: string; label: string; type: 'bool' | 'num' | 'text' | 'select'; options?: string[] };
  const FIELDS: Field[] = [
    { key: 'max-players', label: 'srv.p_max_players', type: 'num' },
    { key: 'gamemode', label: 'srv.p_gamemode', type: 'select', options: ['survival', 'creative', 'adventure', 'spectator'] },
    { key: 'difficulty', label: 'srv.p_difficulty', type: 'select', options: ['peaceful', 'easy', 'normal', 'hard'] },
    { key: 'white-list', label: 'srv.p_whitelist', type: 'bool' },
    { key: 'pvp', label: 'srv.p_pvp', type: 'bool' },
    { key: 'allow-flight', label: 'srv.p_flight', type: 'bool' },
    { key: 'force-gamemode', label: 'srv.p_force_gamemode', type: 'bool' },
    { key: 'spawn-protection', label: 'srv.p_spawn_protection', type: 'num' },
    { key: 'view-distance', label: 'srv.p_view_distance', type: 'num' },
    { key: 'simulation-distance', label: 'srv.p_sim_distance', type: 'num' },
    { key: 'hardcore', label: 'srv.p_hardcore', type: 'bool' },
    { key: 'enable-command-block', label: 'srv.p_command_blocks', type: 'bool' },
    { key: 'level-seed', label: 'srv.p_seed', type: 'text' },
    { key: 'server-port', label: 'srv.p_port', type: 'num' },
  ];
  const DEFAULTS: Record<string, string> = {
    'max-players': '20', gamemode: 'survival', difficulty: 'easy', 'white-list': 'false', pvp: 'true', 'allow-flight': 'false',
    'force-gamemode': 'false', 'spawn-protection': '16', 'view-distance': '10', 'simulation-distance': '10', hardcore: 'false',
    'enable-command-block': 'false', 'level-seed': '', 'server-port': '25565', motd: 'A Minecraft Server',
  };
  const val = (k: string) => sprops[k] ?? DEFAULTS[k] ?? '';
  function setVal(k: string, v: string) { sprops = { ...sprops, [k]: v }; }
  function step(k: string, d: number) {
    const n = Math.max(0, (parseInt(val(k)) || 0) + d);
    setVal(k, String(n));
  }
  let ram = $state(untrack(() => srv.ram_mb));
  async function saveProps() {
    const values: Record<string, string> = {};
    for (const f of FIELDS) values[f.key] = val(f.key);
    values.motd = val('motd');
    await act(async () => {
      await srvapi.saveProperties(srv.id, values);
      await srvapi.update(srv.id, { ram_mb: Number(ram) });
    }, t('srv.saved_restart'));
  }
  const patch = (p: Parameters<typeof srvapi.update>[1]) => act(() => srvapi.update(srv.id, p));

  // Welten aus Instanzen übernehmen
  let importSrc = $state('');
  let instSaves = $state<{ inst: string; save: string; label: string }[]>([]);
  async function loadSaves() {
    const out: { inst: string; save: string; label: string }[] = [];
    for (const i of mc.ov?.instances ?? []) {
      const s = await mcapi.content(`instance:${i.id}`, 'saves').catch(() => []);
      for (const w of s) out.push({ inst: i.id, save: w.file, label: `${w.name} (${i.name})` });
    }
    instSaves = out;
  }
</script>

<div class="detail">
  <div class="hero" style:--c={srv.color}>
    <span class="icon">{srv.name.slice(0, 1).toUpperCase()}</span>
    <div class="info">
      <div class="name">{srv.name}</div>
      <div class="badges">
        <span class="dot st-{srv.status}">●</span>
        <span class="hint small">{t('srv.st_' + srv.status)}{srv.status === 'online' ? ` · ${dur(Date.now() / 1000 - srv.since)}` : ''}</span>
        <span class="badge l-{srv.loader}">{LOADER_NAMES[srv.loader]} {srv.loader_version}</span>
        <span class="badge">{srv.mc_version}</span>
      </div>
    </div>
    <span class="sp"></span>
    {#if net}
      <div class="addr">
        <span class="hint small">LAN</span><button class="mono" title={t('mc.copy')} onclick={() => copy(`${net!.lan}:${net!.port}`)}>{net.lan}:{net.port}</button>
        {#if wan}<span class="hint small">Internet</span><button class="mono" onclick={() => copy(`${wan}:${net!.port}`)}>{wan}:{net.port}</button>{/if}
        {#if srv.upnp}<span class="badge ok">UPnP</span>{/if}
      </div>
    {/if}
    <button class="btn2 ib" title={t('mc.open_folder')} onclick={() => srvapi.openFolder(srv.id)}>📁</button>
    {#if running}
      <button class="stop" disabled={busy} onclick={() => act(() => srvapi.stop(srv.id), t('srv.stopping'))}>■ {t('srv.stop')}</button>
    {:else}
      <button class="play" disabled={busy || installing || !srv.eula} onclick={start}>▶ {t('srv.start')}</button>
    {/if}
  </div>

  {#if installing || prog?.stage === 'error'}
    <div class="prog" class:bad={prog?.stage === 'error'}>
      <span>{prog ? progressText(prog, t) : t('srv.installing')}</span>
      {#if prog && prog.total > 1}<div class="bar"><b style:width="{(prog.done / prog.total) * 100}%"></b></div>{/if}
      {#if prog?.stage === 'error'}<button class="btn2 sm" onclick={() => act(() => srvapi.reinstall(srv.id))}>⟳ {t('srv.retry')}</button>{/if}
    </div>
  {/if}

  {#if srv.installed && !srv.eula}
    <div class="eula">
      <span>{t('srv.eula_needed')}</span>
      <button class="link" onclick={() => api.openUrl('https://aka.ms/MinecraftEULA')}>Minecraft-EULA ↗</button>
      <span class="sp"></span>
      <button class="fix" onclick={() => act(() => srvapi.acceptEula(srv.id))}>{t('srv.eula_accept')}</button>
    </div>
  {/if}

  <div class="kpis">
    <div class="kpi"><div class="k">{t('srv.k_players')}</div><div class="v">{srv.players.length} / {val('max-players')}</div></div>
    <div class="kpi"><div class="k">RAM</div><div class="v">{stats && running ? `${(stats.ram_mb / 1024).toFixed(1)} / ${(srv.ram_mb / 1024).toFixed(0)} GB` : '–'}</div>
      {#if stats && running}<div class="bar"><b style:width="{Math.min(100, (stats.ram_mb / srv.ram_mb) * 100)}%"></b></div>{/if}</div>
    <div class="kpi"><div class="k">CPU</div><div class="v">{stats && running ? `${stats.cpu.toFixed(0)} %` : '–'}</div>
      {#if stats && running}<div class="bar"><b style:width="{Math.min(100, stats.cpu)}%"></b></div>{/if}</div>
    <div class="kpi"><div class="k">{t('srv.k_last')}</div><div class="v sm2">{srv.last_started ? ago(srv.last_started) : '–'}</div></div>
  </div>

  <div class="tabs">
    {#each TABS as x}<button class="tab" class:act={tab === x} onclick={() => (tab = x)}>{t('srvt.' + x)}{x === 'players' && srv.players.length ? ` (${srv.players.length})` : ''}</button>{/each}
  </div>

  <div class="body" class:scroll={tab !== 'console'}>
    {#if tab === 'console'}
      <div class="console" bind:this={box}>
        {#each log.slice(-1500) as l}<div class={lvl(l)}>{l}</div>{:else}<div class="hint">{running ? t('loading') : t('srv.console_empty')}</div>{/each}
      </div>
      <div class="cin">
        <input class="inp cmd" placeholder={t('srv.cmd_ph')} bind:value={cmd} disabled={!running} onkeydown={(e) => e.key === 'Enter' && send()} />
        <button class="btn2" disabled={!running} onclick={send}>{t('srv.send')}</button>
      </div>

    {:else if tab === 'players'}
      {#if !running}<p class="hint">{t('srv.players_offline')}</p>{/if}
      <h4>{t('srv.online')}</h4>
      {#each players?.online ?? [] as p}
        <div class="pl"><img class="head" src={`https://mc-heads.net/avatar/${p}/26`} alt="" /><span class="pn">{p}</span><span class="sp"></span>
          <button class="tiny" onclick={() => quick(`op ${p}`)}>OP</button><button class="tiny" onclick={() => quick(`kick ${p}`)}>Kick</button><button class="tiny bad" onclick={() => confirm(t('srv.ban_q', { name: p })) && quick(`ban ${p}`)}>{t('srv.ban')}</button></div>
      {:else}<p class="hint small">{t('srv.nobody')}</p>{/each}
      <div class="add-row"><input class="inp" placeholder={t('srv.player_name')} bind:value={addName} />
        <button class="btn2" disabled={!running || !addName} onclick={() => { quick(`whitelist add ${addName}`); addName = ''; }}>{t('srv.wl_add')}</button>
        <button class="btn2" disabled={!running || !addName} onclick={() => { quick(`op ${addName}`); addName = ''; }}>OP</button>
        <button class="btn2" disabled={!running || !addName} onclick={() => { quick(`pardon ${addName}`); addName = ''; }}>{t('srv.unban')}</button></div>
      <div class="cols">
        <div><h4>OP ({players?.ops.length ?? 0})</h4>{#each players?.ops ?? [] as p}<div class="pl"><span class="pn">{p}</span><span class="sp"></span><button class="tiny" disabled={!running} onclick={() => quick(`deop ${p}`)}>✕</button></div>{/each}</div>
        <div><h4>Whitelist ({players?.whitelist.length ?? 0})</h4>{#each players?.whitelist ?? [] as p}<div class="pl"><span class="pn">{p}</span><span class="sp"></span><button class="tiny" disabled={!running} onclick={() => quick(`whitelist remove ${p}`)}>✕</button></div>{/each}</div>
        <div><h4>{t('srv.banned')} ({players?.banned.length ?? 0})</h4>{#each players?.banned ?? [] as p}<div class="pl"><span class="pn">{p}</span><span class="sp"></span><button class="tiny" disabled={!running} onclick={() => quick(`pardon ${p}`)}>✕</button></div>{/each}</div>
      </div>

    {:else if tab === 'settings'}
      <div class="auto">
        <div><div class="at">{t('srv.auto_start')}</div><div class="hint small">{t('srv.auto_start_hint')}</div></div><span class="sp"></span>
        <button class="tg2" class:on={srv.auto_start} onclick={() => patch({ auto_start: !srv.auto_start })}><b>{srv.auto_start ? '✓' : '✕'}</b></button>
      </div>
      <h4>server.properties</h4>
      <div class="pgrid">
        {#each FIELDS as f}
          <div class="prow">
            <div class="pl2"><span>{t(f.label)}</span><span class="sp"></span>
              {#if f.type === 'bool'}
                <button class="tg2" class:on={val(f.key) === 'true'} onclick={() => setVal(f.key, val(f.key) === 'true' ? 'false' : 'true')}><b>{val(f.key) === 'true' ? '✓' : '✕'}</b></button>
              {:else if f.type === 'num'}
                <span class="num"><button onclick={() => step(f.key, -1)}>−</button><input value={val(f.key)} oninput={(e) => setVal(f.key, (e.target as HTMLInputElement).value.replace(/\D/g, ''))} /><button onclick={() => step(f.key, 1)}>＋</button></span>
              {:else if f.type === 'select'}
                <select class="sel2" value={val(f.key)} onchange={(e) => setVal(f.key, (e.target as HTMLSelectElement).value)}>
                  {#each f.options ?? [] as o}<option value={o}>{t(`srv.o_${o}`)}</option>{/each}
                </select>
              {:else}
                <input class="txt" placeholder={t('srv.seed_ph')} value={val(f.key)} oninput={(e) => setVal(f.key, (e.target as HTMLInputElement).value)} />
              {/if}
            </div>
            <div class="pk">{f.key}={val(f.key)}</div>
          </div>
        {/each}
      </div>
      <div class="prow"><div class="pl2"><span>{t('srv.p_motd')}</span><span class="sp"></span><input class="txt wide" value={val('motd')} oninput={(e) => setVal('motd', (e.target as HTMLInputElement).value)} /></div><div class="pk">motd={val('motd')}</div></div>
      <div class="pgrid">
        <div class="prow"><div class="pl2"><span>{t('srv.java')}</span><span class="sp"></span><span class="hint small">{t('srv.java_auto')}</span></div><div class="pk">{t('srv.env')}</div></div>
        <div class="prow"><div class="pl2"><span>{t('mc.ram')}</span><span class="sp"></span><input type="range" min="2048" max="16384" step="512" bind:value={ram} /><span class="mono rv">{(ram / 1024).toFixed(1)} GB</span></div><div class="pk">-Xmx{Math.round(ram / 1024)}G</div></div>
      </div>
      <h4>{t('srv.automation')}</h4>
      <div class="pgrid">
        <div class="prow"><div class="pl2"><span>{t('srv.auto_stop')}</span><span class="sp"></span>
          <select class="sel2" value={String(srv.auto_stop_minutes)} onchange={(e) => patch({ auto_stop_minutes: Number((e.target as HTMLSelectElement).value) })}>
            {#each [0, 5, 10, 15, 30, 60] as m}<option value={String(m)}>{m ? `${m} min` : t('srv.never')}</option>{/each}</select></div><div class="pk">{t('srv.auto_stop_hint')}</div></div>
        <div class="prow"><div class="pl2"><span>{t('srv.auto_backup')}</span><span class="sp"></span>
          <select class="sel2" value={String(srv.backup_minutes)} onchange={(e) => patch({ backup_minutes: Number((e.target as HTMLSelectElement).value) })}>
            {#each [0, 15, 30, 60, 120, 360] as m}<option value={String(m)}>{m ? t('srv.every', { m }) : t('srv.off')}</option>{/each}</select></div><div class="pk">{t('srv.keep', { n: srv.backup_keep })}</div></div>
        <div class="prow"><div class="pl2"><span>{t('srv.upnp')}</span><span class="sp"></span>
          <button class="tg2" class:on={srv.upnp} onclick={() => patch({ upnp: !srv.upnp })}><b>{srv.upnp ? '✓' : '✕'}</b></button></div><div class="pk">{t('srv.upnp_hint')}</div></div>
        <div class="prow"><div class="pl2"><span>{t('srv.reach')}</span><span class="sp"></span><button class="btn2 sm" onclick={upnp}>{t('srv.upnp_now')}</button></div><div class="pk">{t('srv.reach_hint')}</div></div>
      </div>
      <details class="guide"><summary>{t('srv.guide_title')}</summary><p class="hint">{t('srv.guide_text', { port: srv.port, lan: net?.lan ?? '' })}</p></details>
      <div class="row-r">
        <span class="hint small">{t('srv.restart_note')}</span>
        <button class="btn2 danger" disabled={running} onclick={() => confirm(t('srv.delete_q', { name: srv.name })) && act(() => srvapi.remove(srv.id))}>{t('srv.delete')}</button>
        <button class="play" disabled={busy} onclick={saveProps}>{t('save')}</button>
      </div>

    {:else if tab === 'worlds'}
      {#if running}<p class="hint">{t('srv.stop_first')}</p>{/if}
      {#each worlds as w}
        <div class="pl"><span class="fi">🌍</span><div><div class="pn">{w.name} {#if w.active}<span class="badge ok">{t('srv.active')}</span>{/if}</div><div class="hint small">{fmtSize(w.size)} · {ago(w.modified)}</div></div><span class="sp"></span>
          {#if !w.active}<button class="btn2 sm" disabled={running} onclick={() => act(() => srvapi.setWorld(srv.id, w.name), t('srv.world_set'))}>{t('srv.use_world')}</button>{/if}
          <button class="btn2 sm danger" disabled={running} onclick={() => confirm(t('srv.world_delete_q', { name: w.name })) && act(() => srvapi.deleteWorld(srv.id, w.name))}>{t('srv.world_reset')}</button></div>
      {:else}<p class="hint">{t('srv.no_worlds')}</p>{/each}
      <h4>{t('srv.world_import')}</h4>
      <div class="add-row">
        <select class="inp" bind:value={importSrc} onfocus={loadSaves}>
          <option value="">{t('srv.pick_world')}</option>
          {#each instSaves as s}<option value={`${s.inst}|${s.save}`}>{s.label}</option>{/each}
        </select>
        <button class="btn2" disabled={running || !importSrc} onclick={() => { const [i, s] = importSrc.split('|'); act(() => srvapi.importWorld(srv.id, i, s), t('srv.world_imported')); }}>{t('srv.copy_world')}</button>
      </div>
      <p class="hint small">{t('srv.world_hint')}</p>

    {:else if tab === 'backups'}
      <div class="add-row">
        <button class="play" disabled={busy} onclick={() => act(() => srvapi.backupNow(srv.id), t('srv.backup_done'))}>{t('srv.backup_now')}</button>
        <span class="hint small">{srv.backup_minutes ? t('srv.backup_auto_info', { m: srv.backup_minutes, n: srv.backup_keep }) : t('srv.backup_auto_off')}</span>
      </div>
      {#each backups as b}
        <div class="pl"><span class="fi">🗄</span><div><div class="pn mono">{b.file}</div><div class="hint small">{fmtSize(b.size)} · {ago(b.created)}</div></div><span class="sp"></span>
          <button class="btn2 sm" disabled={running} onclick={() => confirm(t('srv.restore_q')) && act(() => srvapi.restore(srv.id, b.file), t('srv.restored'))}>{t('srv.restore')}</button>
          <button class="btn2 sm danger" onclick={() => confirm(t('srv.backup_delete_q')) && act(() => srvapi.deleteBackup(srv.id, b.file))}>🗑</button></div>
      {:else}<p class="hint">{t('srv.no_backups')}</p>{/each}

    {:else if tab === 'mods'}
      <div class="add-row">
        <span class="hint small">{mods.length} {t('mc.files')}</span><span class="sp"></span>
        <button class="btn2" onclick={() => act(async () => { const r = await mcapi.fetchMissing(target); toast(r.installed.length ? t('mc.deps_installed', { list: r.installed.join(', ') }) : r.not_found.length ? t('mc.deps_not_found', { list: r.not_found.join(', ') }) : t('mc.deps_none')); })}>🧩 {t('mc.deps_check')}</button>
        <button class="play" onclick={() => discoverFor(target, 'mods')}>＋ {t('mc.add')}</button>
      </div>
      <p class="hint small">{t('srv.mods_hint')}</p>
      {#each mods as f (f.file)}
        <div class="pl">{#if f.icon}<img class="fi" src={f.icon} alt="" />{:else}<span class="fi">🧩</span>{/if}
          <div><div class="pn">{f.title || f.name}</div><div class="hint small mono">{f.version || fmtSize(f.size)}</div></div><span class="sp"></span>
          <Toggle checked={f.enabled} label={f.name} onchange={(v) => act(() => mcapi.toggle(target, 'mods', f.file, v))} />
          <button class="tiny bad" onclick={() => confirm(t('mc.remove_file_q', { name: f.title || f.name })) && act(() => mcapi.removeContent(target, 'mods', f.file))}>🗑</button></div>
      {:else}<p class="hint">{t('mc.no_files')}</p>{/each}
    {/if}
  </div>
</div>

<style>
  .detail { flex: 1; min-width: 0; background: var(--card); border: 1px solid var(--line); border-radius: 12px; display: flex; flex-direction: column; overflow: hidden; }
  .hero { display: flex; align-items: center; gap: 14px; padding: 18px 20px; background: linear-gradient(100deg, color-mix(in srgb, var(--c) 28%, #0b0d17), #141936 70%); flex-wrap: wrap; }
  .icon { width: 56px; height: 56px; border-radius: 12px; background: var(--c); display: grid; place-items: center; font-family: var(--font-head); font-size: 28px; font-weight: 700; color: #0b1a05; flex: none; }
  .name { font-family: var(--font-head); font-size: 26px; font-weight: 700; color: var(--text-strong); }
  .badges { display: flex; gap: 6px; align-items: center; margin-top: 4px; }
  .badge { font-size: 12px; padding: 3px 8px; border-radius: 5px; background: #1c2350; color: #c3c9f3; }
  .badge.ok { background: #15281a; color: #9be0a6; }
  .l-fabric { background: #2b2414; color: #e2cc98; } .l-forge { background: #1d2230; color: #a9bde0; } .l-neoforge { background: #2d1a12; color: #f2ad88; }
  .dot { font-size: 14px; color: var(--muted); }
  .st-online { color: #5ee08c; } .st-starting { color: #e8c36a; } .st-sleeping { color: #7dd3fc; }
  .small { font-size: 13px; }
  .sm2 { font-size: 16px; }
  .sp { flex: 1; }
  .addr { display: flex; align-items: center; gap: 8px; background: #0c0f1d; border: 1px solid var(--line); border-radius: 10px; padding: 7px 12px; }
  .addr .mono, .mono { font-family: var(--font-num); color: var(--text-strong); font-size: 14px; }
  .ib { padding: 8px 12px; }
  .play { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 9px 20px; font-size: 15px; }
  .stop { background: #3a1a14; color: #ffb4a8; border: 1px solid #5a2a20; border-radius: 8px; padding: 9px 18px; font-weight: 700; }
  .prog { padding: 10px 20px; font-size: 14px; border-bottom: 1px solid var(--line); display: flex; flex-direction: column; gap: 6px; }
  .prog.bad { color: #ffb4a8; background: #2a1416; }
  .bar { height: 6px; border-radius: 3px; background: #1c2350; overflow: hidden; margin-top: 6px; }
  .bar b { display: block; height: 100%; background: #6fbf3f; }
  .eula { margin: 12px 20px 0; background: #2a2210; border: 1px solid #5a4a20; border-radius: 12px; padding: 10px 14px; display: flex; align-items: center; gap: 10px; color: #e8c36a; }
  .fix { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 7px 14px; }
  .link { color: var(--accent); font-size: 14px; padding: 0; }
  .kpis { display: grid; grid-template-columns: repeat(4, 1fr); gap: 10px; padding: 12px 20px 0; }
  .kpi { background: #0f1328; border: 1px solid var(--line); border-radius: 10px; padding: 10px 12px; }
  .k { font-size: 11px; letter-spacing: 1.5px; color: #8b92c4; text-transform: uppercase; }
  .v { font-family: var(--font-num); font-size: 20px; color: var(--text-strong); margin-top: 2px; }
  .tabs { padding: 0 14px; margin-top: 10px; }
  .tab.act { box-shadow: inset 0 -2px 0 #6fbf3f; }
  .body { flex: 1; min-height: 0; padding: 14px 20px; display: flex; flex-direction: column; gap: 8px; }
  .console { flex: 1; min-height: 0; overflow: auto; background: #070910; border: 1px solid var(--line); border-radius: 10px; padding: 10px 12px; font-family: var(--font-num); font-size: 12.5px; line-height: 1.6; color: #b9c0ef; user-select: text; white-space: pre-wrap; word-break: break-all; }
  .console .e { color: #ff8a7a; } .console .w { color: #e8c36a; } .console .c { color: #7dd3fc; } .console .p { color: #8fd59a; }
  .cin, .add-row { display: flex; gap: 8px; align-items: center; }
  .cmd { flex: 1; min-width: 0; }
  h4 { font-family: var(--font-head); font-size: 17px; color: var(--text-strong); margin-top: 8px; }
  .pl { display: flex; align-items: center; gap: 10px; padding: 7px 4px; border-bottom: 1px solid var(--line-soft); }
  .head { width: 26px; height: 26px; border-radius: 5px; image-rendering: pixelated; }
  .pn { color: var(--text-strong); }
  .fi { width: 30px; height: 30px; border-radius: 7px; background: #1c2350; display: grid; place-items: center; font-size: 15px; flex: none; object-fit: cover; }
  .tiny { font-size: 12px; padding: 4px 9px; border-radius: 6px; background: var(--card-2); border: 1px solid var(--line); color: var(--text); }
  .tiny.bad:hover { color: #ff8a7a; }
  .cols { display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
  .auto { display: flex; align-items: center; gap: 12px; background: #13201a; border: 1px solid #2a4a2e; border-radius: 10px; padding: 10px 14px; }
  .at { color: var(--text-strong); font-size: 16px; }
  .pgrid { display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: 8px 14px; }
  .prow { display: flex; flex-direction: column; gap: 2px; }
  .pl2 { min-width: 0; display: flex; align-items: center; gap: 8px; background: #0f1328; border: 1px solid var(--line); border-radius: 8px; padding: 6px 10px; font-size: 15px; color: #e6e9fb; min-height: 40px; }
  .pk { font-family: var(--font-num); font-size: 12px; color: #8b92c4; padding-left: 4px; }
  .tg2 { width: 46px; height: 24px; border-radius: 6px; background: #3a1a20; display: inline-flex; align-items: center; padding: 2px; flex: none; }
  .tg2 b { width: 20px; height: 20px; border-radius: 4px; background: #e2546a; color: #fff; font-size: 12px; display: grid; place-items: center; }
  .tg2.on { background: #16331f; justify-content: flex-end; }
  .tg2.on b { background: #6fbf3f; color: #0b1a05; }
  .num { display: inline-flex; align-items: center; background: #0c0f1d; border: 1px solid var(--line); border-radius: 6px; font-family: var(--font-num); }
  .num button { padding: 4px 10px; color: var(--muted); }
  .num input { width: 56px; background: none; border: 0; color: #fff; text-align: right; font-family: var(--font-num); font-size: 14px; padding: 4px 6px; }
  .sel2, .txt { background: #0c0f1d; border: 1px solid var(--line); border-radius: 6px; padding: 5px 12px; font-size: 14px; color: #fff; min-width: 130px; max-width: 100%; }
  .txt { font-family: var(--font-num); }
  .txt.wide { flex: 1; min-width: 200px; }
  .rv { min-width: 64px; text-align: right; }
  input[type='range'] { accent-color: #6fbf3f; width: 160px; }
  .guide { margin-top: 6px; }
  .guide summary { cursor: pointer; color: var(--accent); font-size: 14px; }
  .guide p { white-space: pre-line; margin-top: 6px; }
  .row-r { display: flex; justify-content: flex-end; align-items: center; gap: 10px; padding-top: 10px; }
  .danger:hover:not(:disabled) { border-color: #ef4444; color: #ffb4a8; }
  .sm { font-size: 13px; padding: 5px 10px; }
</style>
