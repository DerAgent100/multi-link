<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { invoke } from '@tauri-apps/api/core';
  import { api, fmtDuration, type Live, type Settings, type SysStats, type VrcInfo, type WtLive, type WidgetPos } from '../lib/api';
  import { t, lang } from '../lib/i18n/index.svelte';
  import { WIDGETS, type WidgetId } from './widgets';

  let settings = $state<Settings | null>(null);
  let live = $state<Live>({ running: null, since: 0 });
  let sys = $state<SysStats | null>(null);
  let wt = $state<WtLive | null>(null);
  let vrc = $state<VrcInfo | null>(null);
  let edit = $state(false);
  let now = $state(Date.now());
  let toasts = $state<{ id: number; title: string; body: string }[]>([]);
  let pos = $state<Record<string, WidgetPos>>({});

  function defaultPos(id: WidgetId): WidgetPos {
    const d = WIDGETS.find((w) => w.id === id)!;
    return { x: Math.round(d.x * window.innerWidth), y: Math.round(d.y * window.innerHeight), visible: true };
  }

  function applySettings(s: Settings) {
    settings = s;
    lang.code = s.language;
    pos = Object.fromEntries(WIDGETS.map((w) => [w.id, s.overlay_widgets[w.id] ?? defaultPos(w.id)]));
  }

  onMount(() => {
    api.getSettings().then(applySettings);
    api.liveStatus().then((l) => (live = l));
    // Neu erzeugtes Fenster: aktuellen Bearbeitungsmodus abfragen
    invoke<boolean>('overlay_is_edit').then((v) => (edit = v));
    const offs = [
      listen<Settings>('settings-changed', (e) => applySettings(e.payload)),
      listen<Live>('game-status', (e) => (live = e.payload)),
      listen<SysStats>('sys-stats', (e) => (sys = e.payload)),
      listen<WtLive>('wt-live', (e) => (wt = e.payload)),
      listen<VrcInfo>('vrchat-osc', (e) => (vrc = e.payload)),
      listen<boolean>('overlay-edit', (e) => (edit = e.payload)),
      listen<{ title: string; body: string }>('overlay-toast', (e) => {
        const id = Date.now();
        toasts = [...toasts, { id, ...e.payload }];
        setTimeout(() => (toasts = toasts.filter((x) => x.id !== id)), 6000);
      }),
    ];
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => {
      clearInterval(timer);
      offs.forEach((p) => p.then((f) => f()));
    };
  });

  // Ziehen im Bearbeitungsmodus
  let drag: { id: string; dx: number; dy: number } | null = null;
  function down(e: PointerEvent, id: string) {
    if (!edit) return;
    const p = pos[id];
    drag = { id, dx: e.clientX - p.x, dy: e.clientY - p.y };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    pos[drag.id] = { ...pos[drag.id], x: Math.max(0, e.clientX - drag.dx), y: Math.max(0, e.clientY - drag.dy) };
  }
  function up() {
    if (!drag) return;
    api.saveWidget(drag.id, pos[drag.id]);
    drag = null;
  }

  function shown(id: WidgetId): boolean {
    if (!pos[id]?.visible) return false;
    if (id === 'warthunder') return edit || (live.running === 'warthunder' && !!wt?.valid);
    if (id === 'vrchat') return edit || live.running === 'vrchat';
    return true;
  }

  const clock = $derived(new Date(now).toLocaleTimeString(lang.code === 'en' ? 'en-GB' : 'de-DE', { hour: '2-digit', minute: '2-digit' }));
  const session = $derived(live.running ? fmtDuration(Math.max(0, now / 1000 - live.since)) : '–');
  const vrcActive = $derived(!!vrc && vrc.last_msg > 0 && now / 1000 - vrc.last_msg < 15);
</script>

<svelte:window onpointermove={move} onpointerup={up} />

<div class="layer" class:edit>
  {#if edit}
    <div class="editbar">
      {t('ov.editing', { key: settings?.overlay_edit_hotkey ?? '' })}
      <button class="btn" onclick={() => api.overlaySetEdit(false)}>{t('ov.done')}</button>
    </div>
  {/if}

  {#each WIDGETS as w (w.id)}
    {#if pos[w.id] && shown(w.id)}
      <div class="w" style:left="{pos[w.id].x}px" style:top="{pos[w.id].y}px" onpointerdown={(e) => down(e, w.id)} role="group" aria-label={t('w.' + w.id)}>
        {#if edit}<span class="grip">⠿</span>{/if}
        {#if w.id === 'fps'}
          <div class="lbl">FPS</div>
          <div class="val cy">{sys?.fps ?? '–'}</div>
        {:else if w.id === 'clock'}
          <div class="lbl">{clock} · {t('w.session')}</div>
          <div class="val">{session}</div>
        {:else if w.id === 'system'}
          <div class="lbl">CPU {sys ? Math.round(sys.cpu) : '–'}%</div>
          <div class="meter"><div style:width="{sys?.cpu ?? 0}%"></div></div>
          <div class="lbl gap">GPU {sys?.gpu != null ? Math.round(sys.gpu) + '%' : '–'}</div>
          <div class="meter"><div style:width="{sys?.gpu ?? 0}%"></div></div>
          <div class="lbl gap">RAM {sys ? sys.ram_used_gb.toFixed(1) : '–'} / {sys ? Math.round(sys.ram_total_gb) : '–'} GB</div>
        {:else if w.id === 'warthunder'}
          <div class="lbl">{t('wt.speed')}</div>
          <div class="val or">{wt?.speed_kmh != null ? Math.round(wt.speed_kmh) : '–'} km/h</div>
          {#if wt?.altitude_m != null}<div class="lbl gap">{t('wt.alt')}</div><div class="val">{Math.round(wt.altitude_m)} m</div>{/if}
        {:else if w.id === 'vrchat'}
          <div class="lbl">VRChat OSC</div>
          <div class="val" class:cy={vrcActive}>{vrcActive ? t('vrc.connected') : t('vrc.waiting_short')}</div>
          {#if vrc}<div class="lbl gap">{Object.keys(vrc.params).length} {t('vrc.params_short')}</div>{/if}
        {/if}
      </div>
    {/if}
  {/each}

  <div class="toasts">
    {#each toasts as x (x.id)}
      <div class="toast"><span class="dot"></span><span><b>{x.title}</b>{#if x.body} · {x.body}{/if}</span></div>
    {/each}
  </div>
</div>

<style>
  :global(html), :global(body) { background: transparent !important; }
  .layer { position: fixed; inset: 0; pointer-events: none; font-family: var(--font); }
  .layer.edit { pointer-events: auto; background: rgba(8, 10, 18, .35); outline: 2px dashed rgba(34, 211, 238, .5); outline-offset: -2px; }
  .editbar {
    position: absolute; top: 14px; left: 50%; transform: translateX(-50%);
    background: rgba(11, 13, 23, .92); border: 1px solid var(--accent); border-radius: 10px; padding: 10px 18px; color: var(--text-strong); font-size: 16px;
    display: flex; gap: 14px; align-items: center;
  }
  .w {
    position: absolute; min-width: 120px; padding: 10px 14px;
    background: rgba(11, 13, 23, .84); border: 1px solid rgba(34, 211, 238, .3); border-radius: 10px; color: #e4e8f5;
  }
  .edit .w { cursor: grab; border-color: var(--accent); }
  .grip { position: absolute; top: 4px; right: 7px; color: #8a92c0; font-size: 12px; }
  .lbl { font-size: 12px; letter-spacing: .1em; text-transform: uppercase; color: #a3abd0; font-weight: 600; }
  .gap { margin-top: 7px; }
  .val { font-family: var(--font-num); font-weight: 600; font-size: 22px; color: #fff; }
  .cy { color: var(--accent); }
  .or { color: var(--action); }
  .meter { height: 6px; width: 140px; background: rgba(255, 255, 255, .1); border-radius: 3px; overflow: hidden; margin-top: 4px; }
  .meter div { height: 100%; background: var(--accent); }
  .toasts { position: absolute; top: 14px; left: 50%; transform: translateX(-50%); display: flex; flex-direction: column; gap: 8px; align-items: center; }
  .toast {
    display: flex; gap: 10px; align-items: center; padding: 10px 16px; font-size: 16px; color: #e4e8f5;
    background: rgba(11, 13, 23, .9); border: 1px solid rgba(255, 90, 54, .6); border-radius: 10px;
  }
  .toast .dot { background: var(--ok); }
</style>
