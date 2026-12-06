<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../../lib/api';
  import { dapi } from '../../lib/destiny/api';
  import { dst, loadStatus } from '../../lib/destiny/store.svelte';
  import { app, saveSettings, toast } from '../../lib/stores.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { errText } from '../../lib/errors';
  import Toggle from '../../lib/components/Toggle.svelte';
  import HotkeyInput from '../../lib/components/HotkeyInput.svelte';

  const s = $derived(app.settings!);
  let clientId = $state(app.settings!.bungie_client_id);
  let secret = $state('');
  let apiKey = $state('');
  let wishText = $state(app.settings!.wishlist_urls.join('\n'));
  let wishCount = $state<number | null>(null);

  onMount(loadStatus);
  const st = $derived(dst.status);

  async function saveOauth() {
    try {
      if (apiKey.trim()) await api.setSecret('bungie_api_key', apiKey);
      if (secret.trim()) await api.setSecret('bungie_client_secret', secret);
      apiKey = secret = '';
      await saveSettings({ ...s, bungie_client_id: clientId.trim() });
      app.secrets = await api.secretStatus();
      await loadStatus();
      toast(t('saved'));
    } catch (e) {
      toast(errText(e));
    }
  }
  async function logout() {
    await dapi.logout();
    dst.inv = null;
    await loadStatus();
  }
  async function saveWishlists() {
    const urls = wishText.split('\n').map((u) => u.trim()).filter((u) => u.startsWith('https://'));
    await saveSettings({ ...s, wishlist_urls: urls });
    wishCount = await dapi.reloadWishlists();
    toast(t('ds.wish_loaded', { n: wishCount.toLocaleString() }));
  }
</script>

<div class="card">
  <h3>{t('ds.account')}</h3>
  <div class="set">
    <div><div>{t('ds.status')}</div><div class="hint">{st?.auth.logged_in ? t('ds.logged_in', { id: st.auth.membership_id }) : t('ds.logged_out')}</div></div>
    {#if st?.auth.logged_in}<button class="btn2" onclick={logout}>{t('ds.logout')}</button>{:else}<button class="btn" disabled={!!st?.auth.missing.length} onclick={() => dapi.login().catch((e) => toast(errText(e)))}>{t('login.button')}</button>{/if}
  </div>
  <div class="set">
    <div><div>{t('ds.manifest')}</div><div class="hint">{t('ds.manifest_hint')}</div></div>
    <span class={st?.manifest_d2 ? 'ok' : 'hint'}>{st?.manifest_d2 ? '● ' + t('ds.ready') : t('ds.not_loaded')}</span>
  </div>
</div>

<div class="card">
  <h3>{t('ds.oauth')}</h3>
  <p class="hint">{t('ds.oauth_hint', { url: st?.redirect ?? '' })}</p>
  {#if st && !st.auth.missing.length && !clientId}
    <p class="ok">{t('ds.builtin')}</p>
  {/if}
  <div class="set">
    <div><div>OAuth client_id</div><button class="hint linkish" onclick={() => api.openUrl('https://www.bungie.net/en/Application')}>bungie.net/en/Application ↗</button></div>
    <input class="inp" placeholder="12345" bind:value={clientId} />
  </div>
  <div class="set">
    <div><div>OAuth client_secret</div><div class="hint">{app.secrets.bungie_client_secret ? '● ' + t('acc.key_saved') : t('ds.secret_hint')}</div></div>
    <input class="inp" type="password" autocomplete="off" placeholder={app.secrets.bungie_client_secret ? '••••••••' : 'client_secret'} bind:value={secret} />
  </div>
  <div class="set">
    <div><div>API-Key</div><div class="hint">{app.secrets.bungie_api_key ? '● ' + t('acc.key_saved') : t('ds.apikey_hint')}</div></div>
    <input class="inp" type="password" autocomplete="off" placeholder={app.secrets.bungie_api_key ? '••••••••' : 'API-Key'} bind:value={apiKey} />
  </div>
  <div class="row end"><button class="btn" onclick={saveOauth}>{t('save')}</button></div>
</div>

<div class="card">
  <h3>{t('ds.view')}</h3>
  <div class="set">
    <div><div>{t('ds.nav')}</div><div class="hint">{t('ds.nav_hint')}</div></div>
    <div class="seg">
      <button class="btn2" class:active={s.destiny_nav === 'column'} onclick={() => saveSettings({ ...s, destiny_nav: 'column' })}>{t('ds.nav_column')}</button>
      <button class="btn2" class:active={s.destiny_nav === 'flyout'} onclick={() => saveSettings({ ...s, destiny_nav: 'flyout' })}>{t('ds.nav_flyout')}</button>
    </div>
  </div>
  <div class="set">
    <div>{t('ds.inv_view')}</div>
    <div class="seg">
      <button class="btn2" class:active={s.destiny_view === 'columns'} onclick={() => saveSettings({ ...s, destiny_view: 'columns' })}>{t('d.view_columns')}</button>
      <button class="btn2" class:active={s.destiny_view === 'buckets'} onclick={() => saveSettings({ ...s, destiny_view: 'buckets' })}>{t('d.view_buckets')}</button>
    </div>
  </div>
  <div class="set"><div><div>{t('ds.hotkey')}</div><div class="hint">{t('ds.hotkey_hint')}</div></div><HotkeyInput value={s.inventory_hotkey} onchange={(v) => saveSettings({ ...s, inventory_hotkey: v })} /></div>
  <div class="set"><div><div>{t('d.farming')}</div><div class="hint">{t('ds.farming_hint')}</div></div><Toggle checked={s.destiny_farming} onchange={(v) => saveSettings({ ...s, destiny_farming: v })} label={t('d.farming')} /></div>
</div>

<div class="card">
  <h3>{t('ds.wishlists')}</h3>
  <p class="hint">{t('ds.wish_hint')}</p>
  <textarea class="inp wish" rows="3" bind:value={wishText} spellcheck="false"></textarea>
  <div class="row end">{#if wishCount !== null}<span class="hint">{t('ds.wish_loaded', { n: wishCount.toLocaleString() })}</span>{/if}<button class="btn2" onclick={saveWishlists}>{t('ds.wish_reload')}</button></div>
</div>

<style>
  .seg { display: flex; gap: 8px; }
  .end { justify-content: flex-end; margin-top: 10px; }
  .linkish { color: var(--accent); text-align: left; font-size: 14px; padding: 0; }
  .wish { width: 100%; font-size: 13px; margin-top: 8px; resize: vertical; }
  .card { margin-bottom: 2px; }
</style>
