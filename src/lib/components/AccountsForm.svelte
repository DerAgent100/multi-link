<script lang="ts">
  import AccountCard from './AccountCard.svelte';
  import { api, type SecretName, type Settings } from '../api';
  import { app, saveSettings, toast } from '../stores.svelte';
  import { t } from '../i18n/index.svelte';
  import { errText } from '../errors';

  const s = $derived(app.settings!);
  let keys = $state<Record<SecretName, string>>({ bungie_api_key: '', wargaming_app_id: '', steam_api_key: '', bungie_client_secret: '', curseforge_api_key: '' });
  let form = $state({
    bungie_name: app.settings!.bungie_name,
    d1_name: app.settings!.d1_name,
    d1_platform: app.settings!.d1_platform,
    wot_nickname: app.settings!.wot_nickname,
    wot_region: app.settings!.wot_region,
    steam_id: app.settings!.steam_id,
    discord_app_id: app.settings!.discord_app_id,
  });

  async function saveAll() {
    try {
      for (const [name, value] of Object.entries(keys) as [SecretName, string][]) {
        if (value.trim()) await api.setSecret(name, value);
      }
      keys = { bungie_api_key: '', wargaming_app_id: '', steam_api_key: '', bungie_client_secret: '', curseforge_api_key: '' };
      app.secrets = await api.secretStatus();
      await saveSettings({ ...s, ...form } as Settings);
      toast(t('saved'));
    } catch (e) {
      toast(errText(e));
    }
  }

  async function removeKey(name: SecretName) {
    await api.setSecret(name, '');
    app.secrets = await api.secretStatus();
  }

  function link(url: string) {
    api.openUrl(url);
  }
</script>

<div class="stack">
  <p class="hint">{t('acc.intro')}</p>

  <div class="card">
    <div class="row head"><h3>Destiny 1 &amp; 2 · Bungie-API</h3><span class={app.secrets.bungie_api_key ? 'ok' : 'hint'}>{app.secrets.bungie_api_key ? '● ' + t('acc.key_saved') : t('acc.key_missing')}</span></div>
    <div class="set">
      <div><div>{t('acc.api_key')}</div><button class="hint linkish" onclick={() => link('https://www.bungie.net/en/Application')}>{t('acc.get_key')} bungie.net/en/Application ↗</button></div>
      <div class="seg">
        <input class="inp" type="password" autocomplete="off" placeholder={app.secrets.bungie_api_key ? '••••••••' : 'API-Key'} bind:value={keys.bungie_api_key} />
        {#if app.secrets.bungie_api_key}<button class="btn2" onclick={() => removeKey('bungie_api_key')}>{t('delete')}</button>{/if}
      </div>
    </div>
    <div class="set"><div><div>{t('acc.bungie_name')}</div><div class="hint">{t('acc.bungie_name_hint')}</div></div><input class="inp" placeholder="Name#1234" bind:value={form.bungie_name} /></div>
    <div class="set">
      <div><div>{t('acc.d1_name')}</div><div class="hint">{t('acc.d1_hint')}</div></div>
      <div class="seg">
        <select class="inp short" bind:value={form.d1_platform}><option value={2}>PlayStation</option><option value={1}>Xbox</option></select>
        <input class="inp" placeholder="PSN / Gamertag" bind:value={form.d1_name} />
      </div>
    </div>
  </div>

  <div class="card">
    <div class="row head"><h3>World of Tanks · Wargaming-API</h3><span class={app.secrets.wargaming_app_id ? 'ok' : 'hint'}>{app.secrets.wargaming_app_id ? '● ' + t('acc.key_saved') : t('acc.key_missing')}</span></div>
    <div class="set">
      <div><div>Application ID</div><button class="hint linkish" onclick={() => link('https://developers.wargaming.net/applications/')}>{t('acc.get_key')} developers.wargaming.net ↗</button></div>
      <div class="seg">
        <input class="inp" type="password" autocomplete="off" placeholder={app.secrets.wargaming_app_id ? '••••••••' : 'Application ID'} bind:value={keys.wargaming_app_id} />
        {#if app.secrets.wargaming_app_id}<button class="btn2" onclick={() => removeKey('wargaming_app_id')}>{t('delete')}</button>{/if}
      </div>
    </div>
    <div class="accline"><AccountCard game="wot" /></div>
    <div class="set">
      <div><div>{t('acc.wot_name')}</div><div class="hint">{t('wot.name_fallback')}</div></div>
      <div class="seg">
        <select class="inp short" bind:value={form.wot_region}><option value="eu">EU</option><option value="na">NA</option><option value="asia">Asia</option></select>
        <input class="inp" placeholder="Nickname" bind:value={form.wot_nickname} />
      </div>
    </div>
  </div>

  <AccountCard game="warthunder" />

  <div class="card">
    <div class="row head"><h3>Steam · {t('acc.steam_title')}</h3><span class={app.secrets.steam_api_key ? 'ok' : 'hint'}>{app.secrets.steam_api_key ? '● ' + t('acc.key_saved') : t('acc.optional')}</span></div>
    <div class="set">
      <div><div>Steam Web API Key</div><button class="hint linkish" onclick={() => link('https://steamcommunity.com/dev/apikey')}>{t('acc.get_key')} steamcommunity.com/dev/apikey ↗</button></div>
      <div class="seg">
        <input class="inp" type="password" autocomplete="off" placeholder={app.secrets.steam_api_key ? '••••••••' : 'API-Key'} bind:value={keys.steam_api_key} />
        {#if app.secrets.steam_api_key}<button class="btn2" onclick={() => removeKey('steam_api_key')}>{t('delete')}</button>{/if}
      </div>
    </div>
    <div class="set"><div><div>SteamID64</div><div class="hint">{t('acc.steamid_hint')}</div></div><input class="inp" placeholder="7656119…" bind:value={form.steam_id} /></div>
  </div>

  <div class="card">
    <div class="row head"><h3>Discord Rich Presence</h3><span class="hint">{t('acc.optional')}</span></div>
    <div class="set">
      <div><div>Application ID</div><button class="hint linkish" onclick={() => link('https://discord.com/developers/applications')}>{t('acc.discord_hint')} ↗</button></div>
      <input class="inp" placeholder="1234567890" bind:value={form.discord_app_id} />
    </div>
  </div>

  <div class="card info">
    <h3>{t('acc.limited_title')}</h3>
    <p class="hint">{t('acc.limited_text')}</p>
  </div>

  <div class="row end"><button class="btn" onclick={saveAll}>{t('save')}</button></div>
</div>

<style>
  .accline { margin: 8px 0 4px; }
  .head { margin-bottom: 4px; }
  .head h3 { margin: 0; }
  .seg { display: flex; gap: 8px; }
  .short { min-width: 120px; }
  .linkish { color: var(--accent); text-align: left; font-size: 14px; padding: 0; }
  .linkish:hover { text-decoration: underline; }
  .end { justify-content: flex-end; }
  .info { border-style: dashed; }
</style>
