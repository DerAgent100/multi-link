<script lang="ts">
  /** Server: Liste links, gewählter Server rechts (Variante 1) + Dialog „Neuer Server“ */
  import { onDestroy, onMount } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { api } from '../../lib/api';
  import { t } from '../../lib/i18n/index.svelte';
  import { app, toast } from '../../lib/stores.svelte';
  import { errText } from '../../lib/errors';
  import { mcapi, srvapi, LOADER_NAMES, type ServerInfo, type VersionEntry } from '../../lib/minecraft/api';
  import { mc, progressText } from '../../lib/minecraft/store.svelte';
  import ServerDetail from './ServerDetail.svelte';

  let servers = $state<ServerInfo[]>([]);
  let creating = $state(false);
  const sel = $derived(servers.find((s) => s.id === mc.selectedServer) ?? servers[0]);

  async function load() {
    servers = await srvapi.list();
  }
  let un: UnlistenFn[] = [];
  onMount(async () => {
    await load();
    un.push(await listen('srv-status', load));
    un.push(await listen('srv-players', load));
    un.push(await listen<{ id: string; stage: string }>('mc-progress', (e) => {
      if (e.payload.id.startsWith('srv:') && (e.payload.stage === 'ready' || e.payload.stage === 'error')) load();
    }));
  });
  onDestroy(() => un.forEach((f) => f()));

  // Neuer Server
  let name = $state('');
  let versions = $state<VersionEntry[]>([]);
  let mcVersion = $state('');
  let loader = $state<'fabric' | 'forge' | 'neoforge'>('fabric');
  let lvs = $state<string[]>([]);
  let lv = $state('');
  let ram = $state(4096);
  let port = $state(25565);
  let eula = $state(false);
  let saving = $state(false);

  async function openNew() {
    creating = true;
    eula = false;
    if (!versions.length) versions = await mcapi.versions(false).catch(() => []);
    if (!mcVersion) mcVersion = versions[0]?.id ?? '';
    port = 25565 + servers.length;
  }
  $effect(() => {
    const [l, v] = [loader, mcVersion];
    lvs = [];
    lv = '';
    if (!v || !creating) return;
    mcapi.loaderVersions(l, v).then((x) => { if (loader === l && mcVersion === v) { lvs = x; lv = x[0] ?? ''; } }).catch(() => {});
  });
  async function create() {
    saving = true;
    try {
      const s = await srvapi.create({ name, mcVersion, loader, loaderVersion: lv, ramMb: Number(ram), port: Number(port), acceptEula: eula });
      creating = false;
      name = '';
      await load();
      mc.selectedServer = s.id;
    } catch (e) {
      toast(errText(e));
    } finally {
      saving = false;
    }
  }
  const statusText = (s: ServerInfo) => {
    const p = mc.progress[`srv:${s.id}`];
    if (p && !['ready', 'error'].includes(p.stage)) return progressText(p, t);
    if (!s.installed) return p?.stage === 'error' ? t('srv.install_failed') : t('srv.installing');
    return t('srv.st_' + s.status) + (s.status === 'online' ? ` · ${s.players.length}` : '');
  };
</script>

<div class="wrap">
  <div class="top">
    <h1>{t('mcp.servers')}</h1>
    <span class="sp"></span>
    <button class="btn2" onclick={() => { mc.discoverKind = 'modpacks'; mc.page = 'discover'; }}>📦 {t('srv.from_pack')}</button>
    <button class="btn2" onclick={openNew}>＋ {t('srv.new')}</button>
  </div>

  {#if !servers.length}
    <div class="card empty-state">
      <h3>{t('srv.empty_title')}</h3>
      <p class="hint">{t('srv.empty_hint')}</p>
      <button class="go" onclick={openNew}>＋ {t('srv.new')}</button>
    </div>
  {:else}
    <div class="split">
      <div class="list scroll">
        {#each servers as s (s.id)}
          <button class="li" class:sel={s.id === sel?.id} onclick={() => (mc.selectedServer = s.id)}>
            <span class="icon" style:background={s.color}>{s.name.slice(0, 1).toUpperCase()}</span>
            <span class="txt">
              <span class="t">{s.name}</span>
              <span class="sub st-{s.status}">● {statusText(s)}</span>
            </span>
          </button>
        {/each}
      </div>
      {#if sel}{#key sel.id}<ServerDetail srv={sel} reload={load} />{/key}{/if}
    </div>
  {/if}
</div>

{#if creating}
  <div class="modal-bg" role="presentation">
    <div class="modal" role="dialog" aria-modal="true" aria-label={t('srv.new')}>
      <h2>{t('srv.new')}</h2>
      <label class="fld"><span>{t('mc.name')}</span><input class="inp" bind:value={name} placeholder={`Server ${mcVersion}`} /></label>
      <div class="fld"><span>{t('mc.loader')}</span>
        <div class="seg">{#each ['fabric', 'forge', 'neoforge'] as const as l}<button class:on={loader === l} onclick={() => (loader = l)}>{LOADER_NAMES[l]}</button>{/each}</div>
      </div>
      <div class="two">
        <label class="fld"><span>{t('mc.version')}</span>
          <select class="inp" bind:value={mcVersion}>{#each versions as v}<option value={v.id}>{v.id}</option>{/each}</select>
        </label>
        <label class="fld"><span>{t('mc.loader_version')}</span>
          <select class="inp" bind:value={lv} disabled={!lvs.length}>{#each lvs as x, i}<option value={x}>{x}{i === 0 ? ` (${t('mc.newest')})` : ''}</option>{:else}<option value="">–</option>{/each}</select>
        </label>
      </div>
      <div class="two">
        <label class="fld"><span>{t('mc.ram')}: {(ram / 1024).toFixed(1)} GB</span><input type="range" min="2048" max="16384" step="512" bind:value={ram} /></label>
        <label class="fld"><span>Port</span><input class="inp" type="number" min="1024" max="65535" bind:value={port} /></label>
      </div>
      <label class="chk"><input type="checkbox" bind:checked={eula} /> {t('srv.eula_check')}
        <button class="link" onclick={() => api.openUrl('https://aka.ms/MinecraftEULA')}>Minecraft-EULA ↗</button></label>
      <p class="hint small">{t('srv.new_hint')}</p>
      <div class="btns">
        <button class="btn2" onclick={() => (creating = false)}>{t('cancel')}</button>
        <button class="go" disabled={saving || !mcVersion || !lvs.length} onclick={create}>{t('mc.create')}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .wrap { height: 100%; display: flex; flex-direction: column; gap: 16px; padding: 22px 26px; }
  .top { display: flex; align-items: center; gap: 10px; }
  .top h1 { font-size: 32px; }
  .sp { flex: 1; }
  .split { display: flex; gap: 16px; flex: 1; min-height: 0; }
  .list { width: 220px; flex: none; display: flex; flex-direction: column; gap: 4px; }
  .li { display: flex; gap: 10px; align-items: center; padding: 9px 10px; border-radius: 10px; border: 1px solid transparent; text-align: left; }
  .li:hover { background: rgba(255, 255, 255, .03); }
  .li.sel { background: var(--card); border-color: #3a7a2a; }
  .icon { width: 38px; height: 38px; border-radius: 9px; flex: none; display: grid; place-items: center; font-family: var(--font-head); font-weight: 700; font-size: 18px; color: #0b1a05; }
  .txt { display: flex; flex-direction: column; min-width: 0; }
  .t { color: var(--text-strong); font-size: 16px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { color: var(--muted); font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .st-online { color: #8fd59a; } .st-starting { color: #e8c36a; } .st-sleeping { color: #7dd3fc; }
  .empty-state { max-width: 560px; display: flex; flex-direction: column; gap: 12px; align-items: flex-start; }
  .go { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 9px 20px; }
  .modal-bg { position: fixed; inset: 0; background: rgba(0, 0, 0, .55); display: grid; place-items: center; z-index: 100; }
  .modal { width: 580px; background: var(--card); border: 1px solid #3b4785; border-radius: 14px; padding: 22px; display: flex; flex-direction: column; gap: 14px; }
  .modal h2 { font-size: 24px; }
  .fld { display: flex; flex-direction: column; gap: 6px; font-size: 14px; color: var(--muted); }
  .fld .inp { min-width: 0; width: 100%; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .seg { display: flex; border: 1px solid #2a2f58; border-radius: 8px; overflow: hidden; }
  .seg button { flex: 1; padding: 8px 0; font-size: 15px; color: var(--muted); }
  .seg button.on { background: rgba(111, 191, 63, .16); color: var(--text-strong); }
  .chk { display: flex; gap: 8px; align-items: center; font-size: 15px; color: var(--text); flex-wrap: wrap; }
  .chk input, input[type='range'] { accent-color: #6fbf3f; }
  .link { color: var(--accent); font-size: 14px; padding: 0; }
  .small { font-size: 13px; }
  .btns { display: flex; justify-content: flex-end; gap: 10px; }
</style>
