<script lang="ts">
  /** Details einer Instanz: Kopf mit Spielen-Knopf, Tabs für Inhalte, Log und Einstellungen */
  import { onDestroy, onMount, untrack } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { api } from '../../lib/api';
  import { t, ago } from '../../lib/i18n/index.svelte';
  import { toast } from '../../lib/stores.svelte';
  import { errText } from '../../lib/errors';
  import Toggle from '../../lib/components/Toggle.svelte';
  import { mcapi, LOADER_NAMES, type ContentFile, type ContentKind, type Instance, type Manual, type Update } from '../../lib/minecraft/api';
  import { mc, busy, discoverFor, fmtHours, fmtSize, loadOverview, progressText } from '../../lib/minecraft/store.svelte';
  import ManualDialog from './ManualDialog.svelte';

  let { inst }: { inst: Instance } = $props();

  type Tab = ContentKind | 'log' | 'settings';
  const tabs: Tab[] = ['mods', 'resourcepacks', 'shaderpacks', 'saves', 'log', 'settings'];
  // Startwerte; die Komponente wird pro Instanz neu erzeugt ({#key})
  let tab = $state<Tab>(untrack(() => inst.loader) === 'vanilla' ? 'resourcepacks' : 'mods');
  let files = $state<ContentFile[]>([]);
  let filter = $state('');
  let log = $state<string[]>([]);
  let starting = $state(false);
  const target = $derived(`instance:${inst.id}`);
  let updates = $state<Update[] | null>(null);
  let checking = $state(false);
  let updating = $state(false);
  let manual = $state<Manual[]>([]);
  let showManual = $state(false);

  // Einstellungen
  let name = $state(untrack(() => inst.name));
  let ram = $state(untrack(() => inst.ram_mb));
  let javaArgs = $state(untrack(() => inst.java_args));

  const running = $derived(mc.ov?.running.includes(inst.id) ?? false);
  const prog = $derived(mc.progress[inst.id]);
  const isBusy = $derived(busy(inst.id) || starting);
  const crash = $derived(mc.crashes[inst.id]);
  const deps = $derived(mc.deps[inst.id]);
  let fetching = $state(false);
  async function fetchMissing() {
    fetching = true;
    try {
      const r = await mcapi.fetchMissing(target, crash?.missing ?? []);
      mc.deps[inst.id] = { report: r, after_crash: !!crash };
      if (!r.installed.length && !r.not_found.length) toast(t('mc.deps_none'));
      await loadFiles();
    } catch (e) {
      toast(errText(e));
    } finally {
      fetching = false;
    }
  }
  const shown = $derived(files.filter((f) => !filter || f.name.toLowerCase().includes(filter.toLowerCase())));
  const visibleTabs = $derived(tabs.filter((x) => inst.loader !== 'vanilla' || x !== 'mods'));

  async function loadFiles() {
    if (tab === 'log' || tab === 'settings') return;
    files = await mcapi.content(target, tab);
  }
  $effect(() => {
    tab;
    loadFiles();
  });

  let un: UnlistenFn[] = [];
  onMount(async () => {
    manual = await mcapi.manualList(inst.id).catch(() => []);
    log = await mcapi.log(inst.id);
    un.push(await listen<{ id: string; line: string }>('mc-log', (e) => {
      if (e.payload.id !== inst.id) return;
      log.push(e.payload.line);
      if (log.length > 2000) log.splice(0, log.length - 2000);
    }));
    un.push(await listen<{ id: string }>('mc-started', (e) => { if (e.payload.id === inst.id) log = []; }));
  });
  onDestroy(() => un.forEach((f) => f()));

  async function play() {
    starting = true;
    try {
      await mcapi.launch(inst.id);
    } catch (e) {
      toast(errText(e));
    } finally {
      starting = false;
    }
  }
  async function stop() {
    if (!confirm(t('mc.kill_q'))) return;
    await mcapi.kill(inst.id).catch((e) => toast(errText(e)));
  }
  async function toggle(f: ContentFile, on: boolean) {
    try {
      await mcapi.toggle(target, tab as ContentKind, f.file, on);
      await loadFiles();
    } catch (e) {
      toast(errText(e));
    }
  }
  async function checkUpdates() {
    checking = true;
    try {
      updates = await mcapi.checkUpdates(target);
      if (!updates.length) toast(t('mc.all_current'));
    } catch (e) {
      toast(errText(e));
    } finally {
      checking = false;
    }
  }
  async function applyUpdates(files: string[]) {
    updating = true;
    try {
      const r = await mcapi.applyUpdates(target, files);
      toast(t('mc.updated_n', { n: r.updated }));
      if (r.errors.length) toast(r.errors.join(' · '));
      if (r.manual.length) { manual = r.manual; showManual = true; }
      updates = null;
      await loadFiles();
    } catch (e) {
      toast(errText(e));
    } finally {
      updating = false;
    }
  }
  async function removeFile(f: ContentFile) {
    if (!confirm(t('mc.remove_file_q', { name: f.title || f.name }))) return;
    try {
      await mcapi.removeContent(target, tab, f.file);
      await loadFiles();
    } catch (e) {
      toast(errText(e));
    }
  }

  async function saveSettings() {
    try {
      await mcapi.update(inst.id, { name, ram_mb: Number(ram), java_args: javaArgs });
      await loadOverview();
      toast(t('saved'));
    } catch (e) {
      toast(errText(e));
    }
  }
  async function raiseRam() {
    ram = Math.min(ram + 2048, 32768);
    await saveSettings();
  }
  async function reinstall() {
    mcapi.install(inst.id).catch((e) => toast(errText(e)));
  }
  async function remove() {
    if (!confirm(t('mc.delete_q', { name: inst.name }))) return;
    try {
      await mcapi.remove(inst.id);
      await loadOverview();
    } catch (e) {
      toast(errText(e));
    }
  }
  async function upload() {
    try {
      const url = await mcapi.uploadLog(inst.id);
      await navigator.clipboard?.writeText(url);
      toast(t('mc.uploaded'));
      api.openUrl(url);
    } catch (e) {
      toast(errText(e));
    }
  }
  function copyLog() {
    navigator.clipboard?.writeText(log.join('\n')).then(() => toast(t('mc.copied')));
  }
  function level(line: string) {
    if (/\/ERROR\]|\bERROR\b|Exception/.test(line)) return 'e';
    if (/\/WARN\]|\bWARN\b/.test(line)) return 'w';
    return '';
  }
</script>

{#snippet depText(r: { installed: string[]; not_found: string[]; manual: { title: string }[] })}
  {#if r.installed.length}<div>✓ {t('mc.deps_installed', { list: r.installed.join(', ') })}</div>{/if}
  {#if r.not_found.length}<div class="warnline">⚠ {t('mc.deps_not_found', { list: r.not_found.join(', ') })}</div>{/if}
  {#if r.manual.length}<div class="warnline">⚠ {t('mc.deps_manual', { list: r.manual.map((m) => m.title).join(', ') })}</div>{/if}
  {#if !r.installed.length && !r.not_found.length && !r.manual.length}<div>{t('mc.deps_none')}</div>{/if}
{/snippet}

<div class="detail">
  <div class="hero" style:--c={inst.color}>
    <span class="icon">{inst.name.slice(0, 1).toUpperCase()}</span>
    <div class="info">
      <div class="name">{inst.name}</div>
      <div class="badges">
        <span class="badge l-{inst.loader}">{LOADER_NAMES[inst.loader]}{inst.loader_version ? ` ${inst.loader_version}` : ''}</span>
        <span class="badge">{inst.mc_version}</span>
        <span class="hint small">
          · {fmtHours(inst.playtime_secs)} {t('mc.played')}
          {#if inst.last_played} · {t('mc.last')} {ago(inst.last_played)}{/if}
        </span>
      </div>
    </div>
    <span class="sp"></span>
    <button class="btn2 icon-btn" title={t('mc.open_folder')} onclick={() => mcapi.openFolder(inst.id)}>📁</button>
    {#if running}
      <button class="btn2" onclick={() => mcapi.openLogWindow(inst.id)}>{t('mc.log_window')}</button>
      <button class="stop" onclick={stop}>■ {t('mc.stop')}</button>
    {:else}
      <button class="play" onclick={play} disabled={isBusy}>▶ {isBusy ? t('mc.preparing') : t('mc.play')}</button>
    {/if}
  </div>

  {#if isBusy || prog?.stage === 'error'}
    <div class="prog" class:bad={prog?.stage === 'error'}>
      <span>{prog ? progressText(prog, t) : t('mc.preparing')}</span>
      {#if prog && prog.total > 1}<div class="bar"><b style:width="{(prog.done / prog.total) * 100}%"></b></div>{/if}
    </div>
  {/if}

  {#if prog?.stage === 'waiting_launcher' && !running}
    <div class="wait">
      <div class="wt">⏳ {t('mc.wait_title')}</div>
      <div>{t('mc.wait_text', { name: inst.name })}</div>
      <div class="row-l"><span class="hint small">{t('mc.wait_restore')}</span><span class="sp"></span><button class="btn2" onclick={() => mcapi.cancelWait(inst.id)}>{t('cancel')}</button></div>
    </div>
  {/if}

  {#if crash && !running}
    <div class="crash">
      <div class="ct">⚠ {t('mc.crashed')}</div>
      <div>{crash.detail}</div>
      <div class="row-l">
        {#if crash.action === 'raise_ram'}<button class="fix" onclick={raiseRam}>{t('mc.fix_ram', { gb: Math.round((ram + 2048) / 1024) })}</button>{/if}
        {#if crash.kind === 'missing_dep'}
          {#if deps?.after_crash}
            <button class="fix" onclick={play}>▶ {t('mc.play_again')}</button>
          {:else}
            <span class="hint small">⏳ {t('mc.deps_fetching')}</span>
          {/if}
        {:else if crash.kind === 'mixin' || crash.kind === 'duplicate'}<button class="fix" onclick={() => (tab = 'mods')}>{t('mc.fix_mods')}</button>{/if}
        <button class="btn2" onclick={() => (tab = 'log')}>{t('mc.show_log')}</button>
        <button class="btn2" onclick={upload}>⇧ mclo.gs</button>
        <span class="sp"></span>
        <button class="btn2" onclick={() => (mc.crashes[inst.id] = null)}>✕</button>
      </div>
      {#if crash.kind === 'missing_dep' && deps?.after_crash}
        <div class="depres">{@render depText(deps.report)}</div>
      {/if}
    </div>
  {/if}

  {#if deps && !deps.after_crash && !crash && (deps.report.installed.length || deps.report.not_found.length)}
    <div class="depbox">
      <div class="depres">{@render depText(deps.report)}</div>
      <button class="btn2 sm" onclick={() => (mc.deps[inst.id] = null)}>✕</button>
    </div>
  {/if}

  {#if manual.length && !showManual}
    <div class="manual">
      <span>⚠ {t('mc.manual_banner', { n: manual.length })}</span>
      <span class="sp"></span>
      <button class="btn2" onclick={() => (showManual = true)}>{t('mc.manual_show')}</button>
    </div>
  {/if}

  <div class="tabs">
    {#each visibleTabs as x}
      <button class="tab" class:act={tab === x} onclick={() => (tab = x)}>{t('mct.' + x)}</button>
    {/each}
  </div>

  <div class="body scroll">
    {#if tab === 'log'}
      <div class="row-l">
        <button class="btn2" onclick={() => mcapi.openLogWindow(inst.id)}>{t('mc.log_window')}</button>
        <button class="btn2" onclick={copyLog}>⧉ {t('mc.copy')}</button>
        <button class="btn2" onclick={upload}>⇧ mclo.gs</button>
      </div>
      <div class="console">
        {#each log.slice(-800) as line}<div class={level(line)}>{line}</div>{:else}<div class="hint">{t('mc.log_empty')}</div>{/each}
      </div>
    {:else if tab === 'settings'}
      <div class="set"><div>{t('mc.name')}</div><input class="inp" bind:value={name} /></div>
      <div class="set">
        <div><div>{t('mc.ram')}</div><div class="hint">{t('mc.ram_hint')}</div></div>
        <div class="row-l"><input type="range" min="1024" max="16384" step="512" bind:value={ram} /><span class="num">{(ram / 1024).toFixed(1)} GB</span></div>
      </div>
      <div class="set"><div><div>{t('mc.java_args')}</div><div class="hint">{t('mc.java_args_hint')}</div></div><input class="inp" bind:value={javaArgs} placeholder="-XX:+UseG1GC" /></div>
      <div class="set"><div><div>{t('mc.version_id')}</div><div class="hint mono">{inst.version_id || '–'}</div></div><button class="btn2" onclick={reinstall} disabled={isBusy || running}>⟳ {t('mc.reinstall')}</button></div>
      <div class="set"><div><div>{t('mc.delete')}</div><div class="hint">{t('mc.delete_hint')}</div></div><button class="btn2 danger" onclick={remove} disabled={running}>{t('delete')}</button></div>
      <div class="row-r"><button class="play" onclick={saveSettings}>{t('save')}</button></div>
    {:else}
      <div class="row-l">
        <input class="inp" placeholder={t('mc.filter')} bind:value={filter} />
        <span class="hint small">{files.length} {t('mc.files')}</span>
        <span class="sp"></span>
        {#if tab !== 'saves'}
          {#if tab === 'mods'}<button class="btn2" onclick={fetchMissing} disabled={fetching}>{fetching ? t('loading') : `🧩 ${t('mc.deps_check')}`}</button>{/if}
          <button class="btn2" onclick={checkUpdates} disabled={checking}>{checking ? t('loading') : `⟳ ${t('mc.check_updates')}`}</button>
          <button class="add" onclick={() => discoverFor(target, tab as 'mods' | 'resourcepacks' | 'shaderpacks')}>＋ {t('mc.add')}</button>
        {/if}
        <button class="btn2" title={t('mc.open_folder')} onclick={() => mcapi.openFolder(inst.id, tab).then(loadFiles)}>📁</button>
      </div>
      {#if updates && updates.length}
        <div class="ups">
          <div class="row-l"><b>{t('mc.updates_found', { n: updates.length })}</b><span class="sp"></span><button class="add" disabled={updating} onclick={() => applyUpdates([])}>{updating ? t('loading') : t('mc.update_all')}</button></div>
          {#each updates as u}
            <div class="up"><span class="fname">{u.title}</span><span class="hint small mono">{u.current || '?'} → {u.latest}</span><span class="sp"></span><button class="btn2 sm" disabled={updating} onclick={() => applyUpdates([u.file])}>{t('mc.update')}</button></div>
          {/each}
        </div>
      {/if}
      {#each shown as f (f.file)}
        <div class="file" class:off={!f.enabled}>
          {#if f.icon}<img class="fi img" src={f.icon} alt="" loading="lazy" />{:else}<span class="fi">{tab === 'saves' ? '🌍' : tab === 'mods' ? '🧩' : '🎨'}</span>{/if}
          <div class="fn">
            <div class="fname">{f.title || f.name}{#if f.source}<span class="src src-{f.source}">{f.source === 'modrinth' ? 'Modrinth' : 'CurseForge'}</span>{/if}</div>
            <div class="hint small mono">{f.version ? `${f.version} · ` : ''}{f.is_dir ? t('mc.folder') : fmtSize(f.size)} · {ago(f.modified)}</div>
          </div>
          <span class="sp"></span>
          {#if tab !== 'saves'}
            <Toggle checked={f.enabled} label={f.name} onchange={(v) => toggle(f, v)} />
            <button class="del" title={t('delete')} onclick={() => removeFile(f)}>🗑</button>
          {/if}
        </div>
      {:else}
        <p class="hint empty-line">{t('mc.no_files')}</p>
      {/each}
    {/if}
  </div>
</div>

{#if showManual}<ManualDialog items={manual} folder={() => mcapi.openFolder(inst.id, 'mods')} onclose={() => (showManual = false)} />{/if}

<style>
  .detail { flex: 1; min-width: 0; background: var(--card); border: 1px solid var(--line); border-radius: 12px; display: flex; flex-direction: column; overflow: hidden; }
  .hero { display: flex; align-items: flex-end; gap: 16px; padding: 22px 20px 18px; background: linear-gradient(100deg, color-mix(in srgb, var(--c) 32%, #0b0d17), #141936 70%); }
  .icon { width: 72px; height: 72px; border-radius: 14px; background: var(--c); display: grid; place-items: center; font-family: var(--font-head); font-size: 34px; font-weight: 700; color: #0b1a05; border: 3px solid rgba(0, 0, 0, .35); flex: none; }
  .info { min-width: 0; }
  .name { font-family: var(--font-head); font-size: 30px; font-weight: 700; color: var(--text-strong); line-height: 1.1; }
  .badges { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; margin-top: 6px; }
  .badge { font-size: 12px; padding: 3px 8px; border-radius: 5px; background: #1c2350; color: #c3c9f3; }
  .l-fabric { background: #2b2414; color: #e2cc98; } .l-quilt { background: #2a1a33; color: #d8b4fe; }
  .l-forge { background: #1d2230; color: #a9bde0; } .l-neoforge { background: #2d1a12; color: #f2ad88; } .l-vanilla { background: #15281a; color: #9be0a6; }
  .small { font-size: 13px; }
  .sp { flex: 1; }
  .icon-btn { padding: 8px 12px; }
  .play { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 10px 22px; font-size: 16px; letter-spacing: .03em; }
  .play:hover:not(:disabled) { filter: brightness(1.08); }
  .stop { background: #3a1a14; color: #ffb4a8; border: 1px solid #5a2a20; border-radius: 8px; padding: 9px 18px; font-weight: 700; }
  .prog { padding: 10px 20px; font-size: 14px; color: var(--text); border-bottom: 1px solid var(--line); display: flex; flex-direction: column; gap: 6px; }
  .prog.bad { color: #ffb4a8; background: #2a1416; }
  .bar { height: 6px; border-radius: 3px; background: #1c2350; overflow: hidden; }
  .bar b { display: block; height: 100%; background: #6fbf3f; transition: width .2s; }
  .crash { margin: 12px 20px 0; background: #2a1416; border: 1px solid #5a2a2e; border-radius: 12px; padding: 12px 14px; display: flex; flex-direction: column; gap: 8px; }
  .ct { color: #ffb4a8; font-weight: 700; font-size: 17px; }
  .wait { margin: 12px 20px 0; background: #13201a; border: 1px solid #2a4a2e; border-radius: 12px; padding: 12px 14px; display: flex; flex-direction: column; gap: 6px; }
  .wt { color: #9be0a6; font-weight: 700; font-size: 17px; }
  .fix { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 7px 14px; }
  .tabs { padding: 0 14px; margin-top: 6px; }
  .tab.act { box-shadow: inset 0 -2px 0 #6fbf3f; }
  .body { flex: 1; min-height: 0; padding: 14px 20px; display: flex; flex-direction: column; gap: 6px; }
  .row-l { display: flex; align-items: center; gap: 8px; }
  .row-r { display: flex; justify-content: flex-end; padding-top: 10px; }
  .file { display: flex; align-items: center; gap: 12px; padding: 8px 4px; border-bottom: 1px solid var(--line-soft); }
  .file.off .fname { color: var(--muted); text-decoration: line-through; }
  .fi { width: 30px; height: 30px; border-radius: 7px; background: #1c2350; display: grid; place-items: center; font-size: 15px; flex: none; }
  .fn { min-width: 0; }
  .fname { color: var(--text-strong); font-size: 15px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .mono { font-family: var(--font-num); }
  .empty-line { padding: 20px 0; }
  .console { background: #070910; border: 1px solid var(--line); border-radius: 10px; padding: 10px 12px; font-family: var(--font-num); font-size: 12.5px; line-height: 1.6; color: #b9c0ef; user-select: text; white-space: pre-wrap; word-break: break-all; }
  .console .e { color: #ff8a7a; } .console .w { color: #e8c36a; }
  .danger:hover:not(:disabled) { border-color: #ef4444; color: #ffb4a8; }
  input[type='range'] { width: 220px; accent-color: #6fbf3f; }
  .add { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 8px 14px; font-size: 15px; }
  .sm { font-size: 13px; padding: 5px 10px; }
  .ups { background: #13201a; border: 1px solid #2a4a2e; border-radius: 10px; padding: 10px 12px; display: flex; flex-direction: column; gap: 4px; margin: 4px 0 8px; }
  .up { display: flex; align-items: center; gap: 10px; padding: 3px 0; }
  .fi.img { object-fit: cover; padding: 0; }
  .src { font-size: 10px; padding: 1px 6px; border-radius: 4px; margin-left: 8px; vertical-align: middle; }
  .src-modrinth { background: #13301f; color: #5ee08c; }
  .src-curseforge { background: #33190f; color: #f48a52; }
  .del { color: var(--muted); padding: 4px 6px; font-size: 14px; }
  .del:hover { color: #ff8a7a; }
  .depbox { margin: 12px 20px 0; background: #13201a; border: 1px solid #2a4a2e; border-radius: 12px; padding: 10px 14px; display: flex; align-items: flex-start; gap: 10px; color: #9be0a6; }
  .depbox .depres { flex: 1; }
  .depres { font-size: 14px; display: flex; flex-direction: column; gap: 3px; color: #9be0a6; }
  .depres .warnline, .warnline { color: #e8c36a; }
  .manual { margin: 12px 20px 0; background: #2a2210; border: 1px solid #5a4a20; border-radius: 12px; padding: 10px 14px; display: flex; align-items: center; gap: 10px; color: #e8c36a; }
</style>
