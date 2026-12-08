<script lang="ts">
  /** Eigenes Log-Fenster beim Minecraft-Start: Live-Log, Filter, Suche, Upload, Absturz-Hilfe */
  import { onMount, tick } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { api } from '../lib/api';
  import { lang, t } from '../lib/i18n/index.svelte';
  import { errText } from '../lib/errors';
  import { mcapi, type Crash, type DepReport, type Instance } from '../lib/minecraft/api';

  let id = $state(new URLSearchParams(location.search).get('id') ?? '');
  let inst = $state<Instance | null>(null);
  let lines = $state<string[]>([]);
  let running = $state(false);
  let since = $state(0);
  let crash = $state<Crash | null>(null);
  let deps = $state<DepReport | null>(null);
  let exitCode = $state<number | null>(null);
  let level = $state<'all' | 'warn' | 'error'>('all');
  let query = $state('');
  let follow = $state(true);
  let msg = $state('');
  let box: HTMLDivElement | undefined = $state();
  let now = $state(Date.now() / 1000);

  const lvl = (l: string) => (/\/ERROR\]|\bERROR\b|Exception|\bat [\w.$]+\(/.test(l) ? 'e' : /\/WARN\]|\bWARN\b/.test(l) ? 'w' : '');
  const counts = $derived({ w: lines.filter((l) => lvl(l) === 'w').length, e: lines.filter((l) => lvl(l) === 'e').length });
  const shown = $derived(
    lines
      .filter((l) => level === 'all' || (level === 'warn' ? lvl(l) !== '' : lvl(l) === 'e'))
      .filter((l) => !query || l.toLowerCase().includes(query.toLowerCase()))
      .slice(-3000),
  );

  async function load(newId: string) {
    id = newId;
    crash = null;
    exitCode = null;
    const ov = await mcapi.overview();
    inst = ov.instances.find((i) => i.id === id) ?? null;
    running = ov.running.includes(id);
    since = ov.running_since[id] ?? 0;
    lines = await mcapi.log(id);
    document.title = `${inst?.name ?? 'Minecraft'} – Log`;
    scrollDown();
  }

  async function scrollDown() {
    if (!follow) return;
    await tick();
    box?.scrollTo({ top: box.scrollHeight });
  }

  onMount(() => {
    api.getSettings().then((s) => (lang.code = s.language));
    load(id);
    const timer = setInterval(() => (now = Date.now() / 1000), 1000);
    const uns = [
      listen<{ id: string }>('mclog-show', (e) => load(e.payload.id)),
      listen<{ id: string; line: string }>('mc-log', (e) => {
        if (e.payload.id !== id) return;
        lines.push(e.payload.line);
        if (lines.length > 6000) lines.splice(0, lines.length - 6000);
        scrollDown();
      }),
      listen<{ id: string }>('mc-started', (e) => {
        if (e.payload.id === id) { running = true; since = Date.now() / 1000; crash = null; deps = null; exitCode = null; lines = []; }
      }),
      listen<{ id: string; report: DepReport; after_crash: boolean }>('mc-deps', (e) => {
        if (e.payload.id === id && e.payload.after_crash) deps = e.payload.report;
      }),
      listen<{ id: string; code: number; crash: Crash | null }>('mc-exit', (e) => {
        if (e.payload.id !== id) return;
        running = false;
        exitCode = e.payload.code;
        crash = e.payload.crash;
      }),
    ];
    return () => { clearInterval(timer); uns.forEach((u) => u.then((f) => f())); };
  });

  function onScroll() {
    if (!box) return;
    follow = box.scrollTop + box.clientHeight >= box.scrollHeight - 30;
  }
  function dur(s: number) {
    const m = Math.floor(s / 60);
    return `${Math.floor(m / 60)}:${String(m % 60).padStart(2, '0')}`;
  }
  async function upload() {
    msg = '';
    try {
      const url = await mcapi.uploadLog(id);
      await navigator.clipboard?.writeText(url);
      msg = t('mc.uploaded');
      api.openUrl(url);
    } catch (e) { msg = errText(e); }
  }
  function copy() {
    navigator.clipboard?.writeText(shown.join('\n')).then(() => (msg = t('mc.copied')));
  }
  async function raiseRam() {
    if (!inst) return;
    const ram = Math.min(inst.ram_mb + 2048, 32768);
    inst = await mcapi.update(id, { ram_mb: ram });
    msg = t('mc.ram_set', { gb: (ram / 1024).toFixed(1) });
  }
  async function restart() {
    msg = '';
    try { await mcapi.launch(id); } catch (e) { msg = errText(e); }
  }
</script>

<div class="win">
  {#if crash}
    <div class="crash">
      <div class="ct">⚠ {t('mc.crashed')}</div>
      <div>{crash.detail}</div>
      <div class="row">
        {#if crash.action === 'raise_ram'}<button class="fix" onclick={raiseRam}>{t('mc.fix_ram', { gb: Math.round(((inst?.ram_mb ?? 4096) + 2048) / 1024) })}</button>{/if}
        {#if crash.kind === 'missing_dep'}
          {#if deps}<button class="fix" onclick={restart}>▶ {t('mc.play_again')}</button>{:else}<span class="wait">⏳ {t('mc.deps_fetching')}</span>{/if}
        {:else if crash.kind === 'mixin' || crash.kind === 'duplicate'}<button class="fix" onclick={() => mcapi.showInApp(id)}>{t('mc.fix_mods')}</button>{/if}
        <button class="b" onclick={upload}>⇧ {t('mc.upload')}</button>
        <span class="sp"></span>
        <button class="b" onclick={restart}>▶ {t('mc.play_again')}</button>
      </div>
      {#if deps}
        <div class="deps">
          {#if deps.installed.length}<div>✓ {t('mc.deps_installed', { list: deps.installed.join(', ') })}</div>{/if}
          {#if deps.not_found.length}<div class="warn">⚠ {t('mc.deps_not_found', { list: deps.not_found.join(', ') })}</div>{/if}
          {#if deps.manual.length}<div class="warn">⚠ {t('mc.deps_manual', { list: deps.manual.map((m) => m.title).join(', ') })}</div>{/if}
        </div>
      {/if}
    </div>
  {:else if running}
    <div class="status ok">● {inst?.name} · {t('mc.running_for', { t: dur(now - since) })}<span class="sp"></span><button class="stop" onclick={() => mcapi.kill(id)}>■ {t('mc.stop')}</button></div>
  {:else if exitCode !== null}
    <div class="status">{t('mc.exited', { code: exitCode })}<span class="sp"></span><button class="b" onclick={restart}>▶ {t('mc.play_again')}</button></div>
  {/if}

  <div class="tools">
    <button class="chip" class:on={level === 'all'} onclick={() => (level = 'all')}>{t('mc.all')}</button>
    <button class="chip" class:on={level === 'warn'} onclick={() => (level = 'warn')}>{t('mc.warnings')} {counts.w + counts.e}</button>
    <button class="chip" class:on={level === 'error'} onclick={() => (level = 'error')}>{t('mc.errors')} {counts.e}</button>
    <input class="search" placeholder={t('mc.search')} bind:value={query} />
    <span class="sp"></span>
    <button class="chip" onclick={copy}>⧉ {t('mc.copy')}</button>
    <button class="chip" onclick={upload}>⇧ mclo.gs</button>
    <button class="chip" onclick={() => mcapi.showInApp(id)}>Multi Link</button>
  </div>
  {#if msg}<div class="msg">{msg}</div>{/if}

  <div class="console" bind:this={box} onscroll={onScroll}>
    {#each shown as l}<div class={lvl(l)}>{l}</div>{:else}<div class="hint">{t('mc.log_empty')}</div>{/each}
  </div>
  {#if !follow}<button class="jump" onclick={() => { follow = true; scrollDown(); }}>↓ {t('mc.to_end')}</button>{/if}
</div>

<style>
  :global(html), :global(body) { height: 100%; overflow: hidden; }
  .win { height: 100vh; display: flex; flex-direction: column; gap: 8px; padding: 10px 12px; position: relative; }
  .sp { flex: 1; }
  .row { display: flex; align-items: center; gap: 8px; }
  .status { display: flex; align-items: center; gap: 10px; padding: 7px 12px; border-radius: 9px; background: var(--card); border: 1px solid var(--line); font-size: 15px; }
  .status.ok { color: #8fd59a; border-color: #2a4a2e; background: #13201a; }
  .crash { background: #2a1416; border: 1px solid #5a2a2e; border-radius: 12px; padding: 12px 14px; display: flex; flex-direction: column; gap: 8px; font-size: 15px; }
  .ct { color: #ffb4a8; font-weight: 700; font-size: 17px; }
  .deps { font-size: 14px; color: #9be0a6; display: flex; flex-direction: column; gap: 3px; }
  .deps .warn { color: #e8c36a; }
  .wait { font-size: 14px; color: var(--muted); }
  .fix { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 7px 14px; font-size: 15px; }
  .b, .stop { border: 1px solid #333a66; border-radius: 8px; padding: 6px 12px; font-size: 14px; color: var(--text); }
  .stop { background: #3a1a14; color: #ffb4a8; border-color: #5a2a20; }
  .tools { display: flex; align-items: center; gap: 6px; }
  .chip { font-size: 13px; padding: 5px 10px; border-radius: 6px; background: var(--card); border: 1px solid var(--line); color: var(--muted); }
  .chip.on { color: var(--text-strong); border-color: #3a4280; }
  .search { background: var(--bg); border: 1px solid #2a2f58; border-radius: 6px; padding: 5px 10px; color: var(--text-strong); font-size: 13px; width: 170px; }
  .msg { font-size: 13px; color: var(--accent); }
  .console { flex: 1; min-height: 0; overflow: auto; background: #070910; border: 1px solid var(--line); border-radius: 10px; padding: 10px 12px; font-family: var(--font-num); font-size: 12.5px; line-height: 1.6; color: #b9c0ef; user-select: text; white-space: pre-wrap; word-break: break-all; }
  .console .e { color: #ff8a7a; } .console .w { color: #e8c36a; }
  .jump { position: absolute; right: 26px; bottom: 22px; background: var(--card); border: 1px solid #3b4785; border-radius: 8px; padding: 6px 12px; font-size: 13px; }
</style>
