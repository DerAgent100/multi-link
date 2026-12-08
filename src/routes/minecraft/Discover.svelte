<script lang="ts">
  /** Entdecken: Mods, Modpacks, Ressourcenpakete und Shader von Modrinth und CurseForge (Liste mit Filterspalte) */
  import { onMount } from 'svelte';
  import { api } from '../../lib/api';
  import { t, ago } from '../../lib/i18n/index.svelte';
  import { app, toast } from '../../lib/stores.svelte';
  import { errText } from '../../lib/errors';
  import { mcapi, srvapi, LOADER_NAMES, type DiscoverKind, type Hit, type Manual, type Query, type ServerInfo, type VersionEntry } from '../../lib/minecraft/api';
  import { mc, loadOverview } from '../../lib/minecraft/store.svelte';
  import ManualDialog from './ManualDialog.svelte';

  const KINDS: DiscoverKind[] = ['mods', 'modpacks', 'resourcepacks', 'shaderpacks'];
  const CATS = ['technology', 'adventure', 'magic', 'optimization', 'utility', 'decoration', 'storage', 'worldgen', 'equipment', 'food', 'library'];

  let servers = $state<ServerInfo[]>([]);
  let versions = $state<VersionEntry[]>([]);
  let kind = $state<DiscoverKind>(mc.discoverKind);
  let source = $state<Query['source']>('both');
  let sort = $state<Query['sort']>('relevance');
  let query = $state('');
  let loaders = $state<string[]>([]);
  let version = $state('');
  let cats = $state<string[]>([]);
  let env = $state<Query['env']>('');
  let hits = $state<Hit[]>([]);
  let total = $state(0);
  let notes = $state<string[]>([]);
  let offset = $state(0);
  let loading = $state(false);
  let error = $state('');
  let installed = $state<Set<string>>(new Set());
  let busy = $state<Record<string, boolean>>({});
  let manual = $state<Manual[] | null>(null);
  let eulaFor = $state<Hit | null>(null);

  // Ziel: Instanz oder Server
  const targets = $derived([
    ...(mc.ov?.instances ?? []).map((i) => ({ value: `instance:${i.id}`, label: i.name, mc: i.mc_version, loader: i.loader })),
    ...servers.map((s) => ({ value: `server:${s.id}`, label: `${s.name} (${t('mc.server')})`, mc: s.mc_version, loader: s.loader })),
  ]);
  let target = $state(mc.target || (mc.selected ? `instance:${mc.selected}` : ''));
  const tgt = $derived(targets.find((x) => x.value === target));

  function applyTarget() {
    if (!tgt) return;
    version = tgt.mc;
    loaders = tgt.loader && tgt.loader !== 'vanilla' ? [tgt.loader] : [];
    if (target.startsWith('server:')) env = 'server';
  }

  async function loadInstalled() {
    if (!target || kind === 'modpacks') return (installed = new Set());
    try {
      const tr = await mcapi.tracked(target);
      installed = new Set(tr.map((x) => `${x.source}:${x.project_id}`));
    } catch { installed = new Set(); }
  }

  async function search(reset = true) {
    if (reset) offset = 0;
    loading = true;
    error = '';
    try {
      const r = await mcapi.search({ query, kind, source, loaders, version, categories: source === 'curseforge' ? [] : cats, env, sort, offset, limit: 20 });
      hits = reset ? r.hits : [...hits, ...r.hits];
      total = r.total;
      notes = r.notes;
    } catch (e) {
      error = errText(e);
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    servers = await srvapi.list().catch(() => []);
    versions = await mcapi.versions(false).catch(() => []);
    if (!target && targets.length) target = targets[0].value;
    applyTarget();
    await loadInstalled();
    search();
  });

  let timer: ReturnType<typeof setTimeout>;
  function onQuery() {
    clearTimeout(timer);
    timer = setTimeout(() => search(), 350);
  }
  function toggleIn(list: string[], v: string) {
    return list.includes(v) ? list.filter((x) => x !== v) : [...list, v];
  }
  function fmtNum(n: number) {
    return n >= 1e6 ? `${(n / 1e6).toFixed(1)} Mio.` : n >= 1e3 ? `${Math.round(n / 1e3)} Tsd.` : String(n);
  }

  async function install(h: Hit) {
    if (!target) return toast(t('mc.pick_target'));
    busy[h.source + h.id] = true;
    try {
      const r = await mcapi.installContent(target, h.source, h.id, kind);
      if (r.installed.length) toast(t('mc.installed_n', { n: r.installed.length, list: r.installed.join(', ') }));
      if (r.manual.length) manual = r.manual;
      if (r.skipped.length) toast(t('mc.deps_skipped', { list: r.skipped.join(', ') }));
      await loadInstalled();
    } catch (e) {
      toast(errText(e));
    } finally {
      busy[h.source + h.id] = false;
    }
  }

  async function installPack(h: Hit) {
    busy[h.source + h.id] = true;
    try {
      const r = await mcapi.installModpack(h.source, h.id);
      await loadOverview();
      mc.selected = r.instance.id;
      toast(t('mc.pack_installed', { name: r.instance.name }));
      if (r.manual.length) manual = r.manual;
      else mc.page = 'instances';
    } catch (e) {
      toast(errText(e));
    } finally {
      busy[h.source + h.id] = false;
    }
  }

  async function packAsServer(h: Hit, accept: boolean) {
    eulaFor = null;
    busy[h.source + h.id + 'srv'] = true;
    try {
      const s = await srvapi.createFromPack(h.id, '', accept);
      mc.selectedServer = s.id;
      mc.page = 'servers';
    } catch (e) {
      toast(errText(e));
    } finally {
      busy[h.source + h.id + 'srv'] = false;
    }
  }
</script>

<div class="wrap">
  <div class="top">
    <h1>{t('mcp.discover')}</h1>
    <span class="sp"></span>
    <div class="seg">
      {#each KINDS as k}<button class:on={kind === k} onclick={() => { kind = k; loadInstalled(); search(); }}>{t('mck.' + k)}</button>{/each}
    </div>
  </div>

  <div class="bar">
    <input class="inp q" placeholder={t('mc.discover_search')} bind:value={query} oninput={onQuery} />
    <div class="seg">
      {#each ['both', 'modrinth', 'curseforge'] as const as s}<button class:on={source === s} onclick={() => { source = s; search(); }}>{t('mcs.' + s)}</button>{/each}
    </div>
    <span class="sp"></span>
    <span class="hint small">{t('mc.sort')}</span>
    <select class="inp sel" bind:value={sort} onchange={() => search()}>
      {#each ['relevance', 'downloads', 'newest', 'updated'] as s}<option value={s}>{t('mcsort.' + s)}</option>{/each}
    </select>
  </div>

  {#if kind !== 'modpacks'}
    <div class="target">
      <span class="hint">{t('mc.install_into')}</span>
      <select class="inp sel wide" bind:value={target} onchange={() => { applyTarget(); loadInstalled(); search(); }}>
        {#each targets as x}<option value={x.value}>{x.label} · {LOADER_NAMES[x.loader] ?? x.loader} {x.mc}</option>{/each}
      </select>
      {#if !targets.length}<span class="hint">{t('mc.no_targets')}</span>{/if}
    </div>
  {/if}

  {#if notes.includes('curseforge_key')}<p class="note">{t('mc.cf_key_missing')} <button class="link" onclick={() => (mc.page = 'settings')}>{t('mcp.settings')} →</button></p>{/if}
  {#each notes.filter((n) => n !== 'curseforge_key') as n}<p class="note">{n}</p>{/each}

  <div class="split">
    <aside class="filters scroll">
      {#if kind === 'mods' || kind === 'modpacks'}
        <div class="fg"><div class="cap">{t('mc.loader').toUpperCase()}</div>
          {#each ['fabric', 'forge', 'neoforge', 'quilt'] as l}
            <label class="chk"><input type="checkbox" checked={loaders.includes(l)} onchange={() => { loaders = toggleIn(loaders, l); search(); }} />{LOADER_NAMES[l]}</label>
          {/each}
        </div>
      {/if}
      <div class="fg"><div class="cap">{t('mc.version').toUpperCase()}</div>
        <select class="inp sel full" bind:value={version} onchange={() => search()}>
          <option value="">{t('mc.all_versions')}</option>
          {#each versions as v}<option value={v.id}>{v.id}</option>{/each}
        </select>
      </div>
      {#if kind === 'mods' && source !== 'curseforge'}
        <div class="fg"><div class="cap">{t('mc.category').toUpperCase()}</div>
          {#each CATS as c}<label class="chk"><input type="checkbox" checked={cats.includes(c)} onchange={() => { cats = toggleIn(cats, c); search(); }} />{t('mccat.' + c)}</label>{/each}
        </div>
        <div class="fg"><div class="cap">{t('mc.env').toUpperCase()}</div>
          <label class="chk"><input type="radio" name="env" checked={env === ''} onchange={() => { env = ''; search(); }} />{t('mc.all')}</label>
          <label class="chk"><input type="radio" name="env" checked={env === 'client'} onchange={() => { env = 'client'; search(); }} />Client</label>
          <label class="chk"><input type="radio" name="env" checked={env === 'server'} onchange={() => { env = 'server'; search(); }} />Server</label>
        </div>
      {/if}
    </aside>

    <div class="results scroll">
      {#if error}<p class="err">{error}</p>{/if}
      {#each hits as h (h.source + h.id)}
        {@const key = h.source + h.id}
        {@const isIn = installed.has(`${h.source}:${h.id}`)}
        <div class="res">
          {#if h.icon}<img class="icon" src={h.icon} alt="" loading="lazy" />{:else}<span class="icon ph">🧩</span>{/if}
          <div class="mid">
            <div class="row1">
              <button class="title" onclick={() => api.openUrl(h.url)} title={h.url}>{h.title}</button>
              <span class="src src-{h.source}">{h.source === 'modrinth' ? 'Modrinth' : 'CurseForge'}</span>
              {#if h.author}<span class="hint small">{t('mc.by')} {h.author}</span>{/if}
            </div>
            <div class="desc">{h.description}</div>
            <div class="meta">
              <span>⇩ {fmtNum(h.downloads)}</span>
              {#if h.updated}<span>{ago(Date.parse(h.updated) / 1000)}</span>{/if}
              {#if h.loaders.length}<span>{h.loaders.map((l) => LOADER_NAMES[l] ?? l).join(' · ')}</span>{/if}
            </div>
          </div>
          <div class="acts">
            {#if kind === 'modpacks'}
              <button class="inst" disabled={busy[key]} onclick={() => installPack(h)}>{busy[key] ? t('loading') : `⇩ ${t('mc.as_instance')}`}</button>
              {#if h.source === 'modrinth' && h.server}
                <button class="btn2 sm" disabled={busy[key + 'srv']} onclick={() => (eulaFor = h)}>⬢ {t('mc.as_server')}</button>
              {/if}
            {:else if isIn}
              <button class="inst done" disabled>✓ {t('mc.installed')}</button>
            {:else}
              <button class="inst" disabled={busy[key] || !target} onclick={() => install(h)}>{busy[key] ? t('loading') : `⇩ ${t('mc.install')}`}</button>
            {/if}
          </div>
        </div>
      {:else}
        {#if !loading}<p class="hint empty-line">{t('mc.no_results')}</p>{/if}
      {/each}
      {#if loading}<p class="hint empty-line">{t('loading')}</p>{/if}
      {#if !loading && hits.length && hits.length < total}
        <button class="btn2 more" onclick={() => { offset += 20; search(false); }}>{t('mc.more')}</button>
      {/if}
    </div>
  </div>
</div>

{#if manual}<ManualDialog items={manual} onclose={() => (manual = null)} />{/if}

{#if eulaFor}
  <div class="modal-bg" role="presentation">
    <div class="modal" role="dialog" aria-modal="true" aria-label={t('mc.as_server')}>
      <h2>{t('mc.as_server')}: {eulaFor.title}</h2>
      <p class="hint">{t('srv.eula_text')}</p>
      <button class="link" onclick={() => api.openUrl('https://aka.ms/MinecraftEULA')}>Minecraft-EULA ↗</button>
      <div class="btns">
        <button class="btn2" onclick={() => (eulaFor = null)}>{t('cancel')}</button>
        <button class="btn2" onclick={() => packAsServer(eulaFor!, false)}>{t('srv.eula_later')}</button>
        <button class="inst" onclick={() => packAsServer(eulaFor!, true)}>{t('srv.eula_accept')}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .wrap { height: 100%; display: flex; flex-direction: column; gap: 12px; padding: 22px 26px; }
  .top, .bar, .target { display: flex; align-items: center; gap: 10px; }
  .top h1 { font-size: 32px; }
  .sp { flex: 1; }
  .seg { display: flex; border: 1px solid #2a2f58; border-radius: 8px; overflow: hidden; flex: none; }
  .seg button { padding: 7px 13px; font-size: 14px; color: var(--muted); }
  .seg button.on { background: rgba(111, 191, 63, .16); color: var(--text-strong); }
  .q { flex: 0 1 420px; min-width: 0; font-family: var(--font); }
  .sel { min-width: 0; width: auto; font-size: 14px; padding: 7px 10px; }
  .sel.wide { min-width: 320px; }
  .sel.full { width: 100%; }
  .small { font-size: 13px; }
  .note { font-size: 14px; color: #e8c36a; }
  .link { color: var(--accent); font-size: 14px; padding: 0; }
  .split { display: flex; gap: 18px; flex: 1; min-height: 0; }
  .filters { width: 190px; flex: none; display: flex; flex-direction: column; gap: 16px; padding-right: 4px; }
  .cap { font-size: 11px; letter-spacing: 1.5px; color: #8b92c4; margin-bottom: 6px; }
  .chk { display: flex; align-items: center; gap: 8px; padding: 3px 0; font-size: 15px; color: var(--text); }
  .chk input { accent-color: #6fbf3f; }
  .results { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 8px; padding-right: 4px; }
  .res { display: flex; gap: 12px; align-items: center; background: var(--card); border: 1px solid var(--line); border-radius: 12px; padding: 12px; }
  .icon { width: 56px; height: 56px; border-radius: 10px; flex: none; object-fit: cover; background: #1c2350; }
  .icon.ph { display: grid; place-items: center; font-size: 24px; }
  .mid { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .row1 { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .title { color: var(--text-strong); font-size: 17px; font-weight: 600; padding: 0; text-align: left; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .title:hover { color: var(--accent); }
  .src { font-size: 11px; padding: 2px 7px; border-radius: 5px; flex: none; }
  .src-modrinth { background: #13301f; color: #5ee08c; }
  .src-curseforge { background: #33190f; color: #f48a52; }
  .desc { color: var(--muted); font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .meta { display: flex; gap: 14px; color: #8b92c4; font-size: 13px; }
  .acts { display: flex; flex-direction: column; gap: 6px; align-items: stretch; flex: none; }
  .inst { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 8px 16px; font-size: 15px; }
  .inst.done { background: #1f3a24; color: #8fd59a; }
  .sm { font-size: 13px; padding: 6px 12px; }
  .more { align-self: center; margin: 8px 0 16px; }
  .err { color: #ffb4a8; }
  .empty-line { padding: 20px 0; }
  .modal-bg { position: fixed; inset: 0; background: rgba(0, 0, 0, .55); display: grid; place-items: center; z-index: 100; }
  .modal { width: 520px; background: var(--card); border: 1px solid #3b4785; border-radius: 14px; padding: 22px; display: flex; flex-direction: column; gap: 12px; }
  .modal h2 { font-size: 22px; }
  .btns { display: flex; justify-content: flex-end; gap: 10px; }
</style>
