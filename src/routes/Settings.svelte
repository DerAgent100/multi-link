<script lang="ts">
  import { onMount } from 'svelte';
  import { getVersion } from '@tauri-apps/api/app';
  import { api, type Settings } from '../lib/api';
  import { app, saveSettings, refreshGames, toast } from '../lib/stores.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { errText } from '../lib/errors';
  import Toggle from '../lib/components/Toggle.svelte';
  import HotkeyInput from '../lib/components/HotkeyInput.svelte';
  import AccountsForm from '../lib/components/AccountsForm.svelte';
  import { WIDGETS } from '../overlay/widgets';
  import DestinySettings from './destiny/DestinySettings.svelte';

  const tabs = ['general', 'accounts', 'destiny', 'overlay', 'games', 'notifications', 'data', 'about'];
  const s = $derived(app.settings!);

  let version = $state('');
  let data = $state<{ path: string; size: number } | null>(null);
  let update = $state<string | null | undefined>(undefined);
  let checking = $state(false);
  // Grafikbeschleunigung wirkt erst nach einem Neustart
  const accelAtStart = app.settings!.hardware_acceleration;

  onMount(async () => {
    version = await getVersion();
    data = await api.dataInfo();
  });

  async function set(patch: Partial<Settings>) {
    await saveSettings({ ...s, ...patch });
  }

  async function toggleGame(id: string, on: boolean) {
    const all = app.games.map((g) => g.id);
    const current = s.enabled_games.length ? s.enabled_games : all;
    const next = on ? [...new Set([...current, id])] : current.filter((x) => x !== id);
    await set({ enabled_games: next });
    await refreshGames();
  }

  async function rescan() {
    app.games = await api.scanGames();
    toast(t('games.scanned', { n: app.games.filter((g) => g.installed).length }));
  }

  async function checkUpdate() {
    checking = true;
    try { update = await api.checkUpdate(); } catch (e) { toast(errText(e)); update = null; }
    checking = false;
  }

  function widgetVisible(id: string): boolean {
    return s.overlay_widgets[id]?.visible ?? true;
  }
  async function setWidget(id: string, visible: boolean) {
    const def = WIDGETS.find((w) => w.id === id)!;
    const pos = s.overlay_widgets[id] ?? { x: def.x * screen.width, y: def.y * screen.height, visible: true };
    await set({ overlay_widgets: { ...s.overlay_widgets, [id]: { ...pos, visible } } });
  }
</script>

<div class="page">
  <h1>{t('nav.settings')}</h1>
  <div class="tabs">
    {#each tabs as tab}
      <button class="tab" class:act={app.settingsTab === tab} onclick={() => (app.settingsTab = tab)}>{t('stab.' + tab)}</button>
    {/each}
  </div>

  {#if app.settingsTab === 'general'}
    <div class="card">
      <div class="set">
        <span>{t('set.language')}</span>
        <select class="inp short" value={s.language} onchange={(e) => set({ language: (e.target as HTMLSelectElement).value as 'de' | 'en' })}>
          <option value="de">Deutsch</option><option value="en">English</option>
        </select>
      </div>
      <div class="set"><div><div>{t('set.autostart')}</div><div class="hint">{t('set.autostart_hint')}</div></div><Toggle checked={s.autostart} onchange={(v) => set({ autostart: v })} label={t('set.autostart')} /></div>
      <div class="set"><div><div>{t('set.tray')}</div><div class="hint">{t('set.tray_hint')}</div></div><Toggle checked={s.close_to_tray} onchange={(v) => set({ close_to_tray: v })} label={t('set.tray')} /></div>
      <div class="set"><div><div>{t('set.discord')}</div><div class="hint">{t('set.discord_hint')}</div></div><Toggle checked={s.discord_enabled} onchange={(v) => set({ discord_enabled: v })} label={t('set.discord')} /></div>
      <div class="set">
        <div><div>{t('set.gpu')}</div><div class="hint">{t('set.gpu_hint')}</div></div>
        <div class="seg">
          {#if s.hardware_acceleration !== accelAtStart}<button class="btn" onclick={() => api.restartApp()}>{t('set.restart')}</button>{/if}
          <Toggle checked={s.hardware_acceleration} onchange={(v) => set({ hardware_acceleration: v })} label={t('set.gpu')} />
        </div>
      </div>
      <div class="set"><div><div>{t('set.vrchat')}</div><div class="hint">{t('set.vrchat_hint')}</div></div><Toggle checked={s.vrchat_osc} onchange={(v) => set({ vrchat_osc: v })} label={t('set.vrchat')} /></div>
    </div>

  {:else if app.settingsTab === 'accounts'}
    <AccountsForm />

  {:else if app.settingsTab === 'destiny'}
    <DestinySettings />

  {:else if app.settingsTab === 'overlay'}
    <div class="card">
      <div class="set"><div><div>{t('ov.toggle')}</div><div class="hint">{t('ov.toggle_hint')}</div></div><HotkeyInput value={s.overlay_hotkey} onchange={(v) => set({ overlay_hotkey: v })} /></div>
      <div class="set"><div><div>{t('ov.edit')}</div><div class="hint">{t('ov.edit_hint')}</div></div><HotkeyInput value={s.overlay_edit_hotkey} onchange={(v) => set({ overlay_edit_hotkey: v })} /></div>
      <div class="set"><div><div>{t('ov.arrange')}</div><div class="hint">{t('ov.arrange_hint')}</div></div><button class="btn2" onclick={() => api.overlaySetEdit(true)}>{t('ov.arrange_btn')}</button></div>
      <div class="set">
        <div><div>{t('ov.presentmon')}</div><div class="hint">{t('ov.presentmon_hint')}</div></div>
        <input class="inp" placeholder="C:\…\PresentMon.exe" value={s.presentmon_path} onchange={(e) => set({ presentmon_path: (e.target as HTMLInputElement).value.trim() })} />
      </div>
    </div>
    <div class="card">
      <h3>{t('ov.widgets')}</h3>
      {#each WIDGETS as w}
        <div class="set"><div><div>{t('w.' + w.id)}</div><div class="hint">{t('w.' + w.id + '_hint')}</div></div><Toggle checked={widgetVisible(w.id)} onchange={(v) => setWidget(w.id, v)} label={t('w.' + w.id)} /></div>
      {/each}
    </div>
    <div class="card">
      <h3>{t('ov.per_game')}</h3>
      {#each app.games.filter((g) => g.enabled) as g}
        <div class="set">
          <span><span class="dot" style:background={g.color}></span>&nbsp; {g.name}</span>
          <div class="seg">
            {#each ['auto', 'hotkey', 'off'] as const as m}
              <button class="btn2" class:active={(s.overlay_mode[g.id] ?? 'auto') === m} onclick={() => set({ overlay_mode: { ...s.overlay_mode, [g.id]: m } })}>{t('gs.mode_' + m)}</button>
            {/each}
          </div>
        </div>
      {/each}
    </div>

  {:else if app.settingsTab === 'games'}
    <div class="row"><p class="hint">{t('games.intro')}</p><button class="btn2" onclick={rescan}>{t('games.rescan')}</button></div>
    <div class="card">
      {#each app.games as g}
        <div class="set">
          <div><div><span class="dot" style:background={g.color}></span>&nbsp; {g.name}</div><div class="hint">{g.installed ? t('game.installed_via', { src: g.source ?? '' }) : t('game.not_installed')}</div></div>
          <Toggle checked={g.enabled} onchange={(v) => toggleGame(g.id, v)} label={g.name} />
        </div>
      {/each}
    </div>

  {:else if app.settingsTab === 'notifications'}
    <div class="card">
      <div class="set"><span>{t('n.friend')}</span><Toggle checked={s.notify_friend_online} onchange={(v) => set({ notify_friend_online: v })} label={t('n.friend')} /></div>
      <div class="set"><span>{t('n.news')}</span><Toggle checked={s.notify_news} onchange={(v) => set({ notify_news: v })} label={t('n.news')} /></div>
      <div class="set"><div><div>{t('n.overlay')}</div><div class="hint">{t('n.overlay_hint')}</div></div><Toggle checked={s.notify_in_overlay} onchange={(v) => set({ notify_in_overlay: v })} label={t('n.overlay')} /></div>
    </div>

  {:else if app.settingsTab === 'data'}
    <div class="card">
      <div class="set">
        <div><div>{t('d.history')}</div><div class="hint">{t('d.history_hint')}</div></div>
        <select class="inp short" value={String(s.history_days)} onchange={(e) => set({ history_days: Number((e.target as HTMLSelectElement).value) })}>
          <option value="30">30 {t('d.days')}</option><option value="90">90 {t('d.days')}</option><option value="180">180 {t('d.days')}</option>
          <option value="365">1 {t('d.year')}</option><option value="730">2 {t('d.years')}</option><option value="0">{t('d.unlimited')}</option>
        </select>
      </div>
      <div class="set"><div><div>{t('d.db')}</div><div class="hint num-s">{data?.path}</div></div><span class="num">{data ? (data.size / 1048576).toFixed(1) + ' MB' : ''}</span></div>
      <div class="set"><span>{t('d.cleanup')}</span><button class="btn2" onclick={async () => { await api.cleanupNow(); data = await api.dataInfo(); toast(t('d.cleaned')); }}>{t('d.cleanup_btn')}</button></div>
      <div class="set"><div><div>{t('d.keys')}</div><div class="hint">{t('d.keys_hint')}</div></div></div>
    </div>

  {:else if app.settingsTab === 'about'}
    <div class="card">
      <div class="set"><span>Multi Link</span><span class="num">v{version}</span></div>
      <div class="set">
        <span>{t('a.update')}</span>
        <div class="seg">
          {#if update}<span class="ok">{t('a.update_found', { v: update })}</span><button class="btn" onclick={() => api.installUpdate()}>{t('a.install')}</button>
          {:else if update === null}<span class="hint">{t('a.up_to_date')}</span>{/if}
          <button class="btn2" disabled={checking} onclick={checkUpdate}>{checking ? t('loading') : t('a.check')}</button>
        </div>
      </div>
      <div class="set"><span>{t('a.setup_again')}</span><button class="btn2" onclick={() => set({ setup_done: false })}>{t('a.setup_btn')}</button></div>
      <div class="set"><span>GitHub</span><button class="btn2" onclick={() => api.openUrl('https://github.com/DerAgent100/multi-link')}>github.com/DerAgent100/multi-link ↗</button></div>
    </div>
    <p class="hint">{t('a.disclaimer')}</p>
  {/if}
</div>

<style>
  .page { padding: 28px 32px; display: flex; flex-direction: column; gap: 18px; }
  .short { min-width: 150px; }
  .seg { display: flex; gap: 8px; align-items: center; }
  .num-s { font-family: var(--font-num); font-size: 12px; }
</style>
