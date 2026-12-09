<script lang="ts">
  /** Konto-Karte (Variante 2): World of Tanks mit Wargaming-Login, War Thunder mit Gaijin-Fenster */
  import { onMount } from 'svelte';
  import { api, type WotAccount } from '../api';
  import { t } from '../i18n/index.svelte';
  import { app, openSettings, toast } from '../stores.svelte';
  import { errText } from '../errors';

  let { game, compact = false }: { game: 'wot' | 'warthunder'; compact?: boolean } = $props();

  let acc = $state<WotAccount | null>(null);
  let region = $state(app.settings?.wot_region || 'eu');
  let busy = $state(false);

  onMount(async () => {
    if (game === 'wot') acc = await api.wotAccount().catch(() => null);
  });

  async function login() {
    if (!acc?.app_id_set) {
      toast(t('wot.need_app_id'));
      openSettings('accounts');
      return;
    }
    busy = true;
    try {
      acc = await api.wotLogin(region);
      toast(t('wot.logged_in', { name: acc.nickname }));
    } catch (e) {
      toast(errText(e));
    } finally {
      busy = false;
    }
  }
  async function logout() {
    if (!confirm(t('wot.logout_q'))) return;
    acc = await api.wotLogout();
  }
  const fmtDate = (s: number) => new Date(s * 1000).toLocaleDateString();
  const REGIONS: Record<string, string> = { eu: 'EU', na: 'NA', asia: 'Asia' };
  const profileUrl = () => `https://worldoftanks.${acc?.region === 'na' ? 'com' : acc?.region === 'asia' ? 'asia' : 'eu'}/${app.settings?.language === 'en' ? 'en' : 'de'}/community/accounts/${acc?.account_id}-${acc?.nickname}/`;
  const gaijin = (url: string, key: string) => api.openToolWindow(url, `Gaijin – ${t(key)}`);
</script>

<div class="card acc" class:compact>
  {#if game === 'wot'}
    <h3>{t('wot.account')}</h3>
    {#if acc?.logged_in}
      <div class="who">
        <span class="av wot">{acc.nickname.slice(0, 1).toUpperCase()}</span>
        <div><div class="name">{acc.nickname}</div><div class="ok">● {t('wot.via_wargaming')}</div></div>
      </div>
      <div class="kv"><span>{t('wot.region')}</span><span>{REGIONS[acc.region] ?? acc.region}</span></div>
      <div class="kv"><span>{t('wot.valid_until')}</span><span>{fmtDate(acc.expires_at)}</span></div>
      <div class="btns">
        <button class="btn2" onclick={() => api.openUrl(profileUrl())}>{t('wot.profile')} ↗</button>
        <button class="btn2" onclick={logout}>{t('wot.logout')}</button>
      </div>
    {:else}
      <p class="hint">{t('wot.login_hint')}</p>
      <div class="btns">
        <select class="inp reg" bind:value={region}>{#each Object.entries(REGIONS) as [k, v]}<option value={k}>{v}</option>{/each}</select>
        <button class="login" disabled={busy} onclick={login}>{busy ? t('wot.waiting') : t('wot.login')}</button>
      </div>
      {#if busy}<p class="hint small">{t('wot.browser_hint')}</p>{/if}
    {/if}
  {:else}
    <h3>{t('wt.account')}</h3>
    <p class="hint">{t('wt.account_hint')}</p>
    <div class="btns wrap">
      <button class="login" onclick={() => gaijin('https://store.gaijin.net/user.php', 'wt.acc_open')}>{t('wt.acc_open')} ↗</button>
      <button class="btn2" onclick={() => gaijin('https://warthunder.com/en/community/', 'wt.acc_profile')}>{t('wt.acc_profile')} ↗</button>
      <button class="btn2" onclick={() => gaijin('https://store.gaijin.net/catalog.php?category=WarThunder', 'wt.acc_store')}>{t('wt.acc_store')} ↗</button>
    </div>
  {/if}
</div>

<style>
  .acc { display: flex; flex-direction: column; gap: 8px; }
  .acc h3 { margin-bottom: 2px; }
  .who { display: flex; gap: 10px; align-items: center; }
  .av { width: 36px; height: 36px; border-radius: 9px; display: grid; place-items: center; font-family: var(--font-head); font-weight: 700; font-size: 18px; color: #0b1a05; flex: none; }
  .av.wot { background: #9fd04a; }
  .name { color: var(--text-strong); font-size: 17px; }
  .ok { color: #8fd59a; font-size: 13px; }
  .kv { display: flex; justify-content: space-between; padding: 5px 0; border-bottom: 1px solid var(--line-soft); font-size: 14px; }
  .btns { display: flex; gap: 8px; align-items: center; margin-top: 4px; }
  .btns.wrap { flex-wrap: wrap; }
  .login { background: #1f3a24; color: #9be0a6; border: 1px solid #2a4a2e; border-radius: 8px; padding: 8px 14px; font-weight: 700; font-size: 15px; }
  .login:hover:not(:disabled) { filter: brightness(1.15); }
  .reg { min-width: 0; width: 84px; font-family: var(--font); }
  .small { font-size: 13px; }
</style>
