<script lang="ts">
  /** Minecraft-Einstellungen: Speicherort, Standard-RAM, Azure-App-ID, Verhalten beim Start */
  import { api } from '../../lib/api';
  import { t } from '../../lib/i18n/index.svelte';
  import { app, saveSettings, toast } from '../../lib/stores.svelte';
  import Toggle from '../../lib/components/Toggle.svelte';
  import { mcapi } from '../../lib/minecraft/api';
  import { mc, loadOverview } from '../../lib/minecraft/store.svelte';

  const s = $derived(app.settings!);
  let dir = $state(app.settings!.mc_dir);
  let ram = $state(app.settings!.mc_ram_mb);
  let clientId = $state(app.settings!.mc_client_id);
  let cfKey = $state('');
  async function saveCfKey() {
    try {
      await api.setSecret('curseforge_api_key', cfKey);
      cfKey = '';
      app.secrets = await api.secretStatus();
      toast(t('saved'));
    } catch (e) {
      toast(String(e));
    }
  }

  async function save() {
    await saveSettings({ ...s, mc_dir: dir.trim(), mc_ram_mb: Number(ram), mc_client_id: clientId.trim() });
    await loadOverview();
    toast(t('saved'));
  }
  const GUIDE = 'https://github.com/DerAgent100/multi-link#microsoft-anmeldung-f%C3%BCr-minecraft';
</script>

<div class="wrap scroll">
  <h1>{t('mcp.settings')}</h1>

  <div class="card">
    <h3>{t('mc.set_storage')}</h3>
    <div class="set">
      <div><div>{t('mc.set_dir')}</div><div class="hint">{t('mc.set_dir_hint')}</div><div class="hint mono">{mc.ov?.root}</div></div>
      <div class="row-l"><input class="inp" bind:value={dir} placeholder={t('mc.default')} /><button class="btn2" onclick={() => mcapi.openFolder('')}>📁</button></div>
    </div>
    <div class="set">
      <div><div>{t('mc.set_ram')}</div><div class="hint">{t('mc.set_ram_hint')}</div></div>
      <div class="row-l"><input type="range" min="1024" max="16384" step="512" bind:value={ram} /><span class="num">{(ram / 1024).toFixed(1)} GB</span></div>
    </div>
  </div>

  <div class="card">
    <h3>{t('mc.set_via')}</h3>
    <div class="set">
      <div><div>{t('mc.set_via_q')}</div><div class="hint">{t('mc.set_via_hint')}</div></div>
      <div class="seg">
        {#each ['auto', 'official', 'multilink'] as const as m}
          <button class:on={s.mc_launch_via === m} onclick={() => saveSettings({ ...s, mc_launch_via: m }).then(loadOverview)}>{t('mc.via_' + m)}</button>
        {/each}
      </div>
    </div>
    {#if mc.ov && !mc.ov.official}<p class="warnline">{t('mc.no_official')}</p>{/if}
    <p class="hint small">{t('mc.via_restore_hint')}</p>
  </div>

  <div class="card">
    <h3>{t('mc.set_login')}</h3>
    <div class="set">
      <div>
        <div>{t('mc.set_client_id')}</div>
        <div class="hint">{t('mc.set_client_id_hint')}</div>
        <button class="link" onclick={() => api.openUrl(GUIDE)}>{t('mc.guide')} ↗</button>
      </div>
      <input class="inp" bind:value={clientId} placeholder="00000000-0000-0000-0000-000000000000" />
    </div>
    {#if mc.ov && !mc.ov.client_id_set}<p class="warnline">{t('mc.need_client_id')}</p>{/if}
  </div>

  <div class="card">
    <h3>CurseForge</h3>
    <div class="set">
      <div>
        <div>{t('mc.cf_key')} {#if app.secrets?.curseforge_api_key}<span class="okb">✓ {t('mc.cf_key_set')}</span>{/if}</div>
        <div class="hint">{t('mc.cf_key_hint')}</div>
        <button class="link" onclick={() => api.openUrl('https://console.curseforge.com/')}>console.curseforge.com ↗</button>
      </div>
      <div class="row-l"><input class="inp" type="password" bind:value={cfKey} placeholder="$2a$10$…" /><button class="btn2" onclick={saveCfKey} disabled={!cfKey.trim()}>{t('save')}</button></div>
    </div>
  </div>

  <div class="card">
    <h3>{t('mc.set_launch')}</h3>
    <div class="set">
      <div><div>{t('mc.set_hide')}</div><div class="hint">{t('mc.set_hide_hint')}</div></div>
      <Toggle checked={s.mc_hide_on_launch} label={t('mc.set_hide')} onchange={(v) => saveSettings({ ...s, mc_hide_on_launch: v })} />
    </div>
  </div>

  <div class="row-r"><button class="go" onclick={save}>{t('save')}</button></div>
</div>

<style>
  .wrap { height: 100%; padding: 22px 26px; display: flex; flex-direction: column; gap: 16px; max-width: 980px; }
  h1 { font-size: 32px; }
  .row-l { display: flex; align-items: center; gap: 8px; }
  .row-r { display: flex; justify-content: flex-end; }
  .mono { font-family: var(--font-num); font-size: 13px; }
  .link { color: var(--accent); font-size: 14px; padding: 0; margin-top: 4px; }
  .okb { color: #8fd59a; font-size: 13px; margin-left: 6px; }
  .warnline { color: #e8c36a; font-size: 14px; padding-top: 8px; }
  .seg { display: flex; border: 1px solid #2a2f58; border-radius: 8px; overflow: hidden; flex: none; }
  .seg button { padding: 7px 14px; font-size: 14px; color: var(--muted); }
  .seg button.on { background: rgba(111, 191, 63, .16); color: var(--text-strong); }
  .small { font-size: 13px; padding-top: 6px; }
  .go { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 10px 22px; }
  input[type='range'] { width: 220px; accent-color: #6fbf3f; }
</style>
