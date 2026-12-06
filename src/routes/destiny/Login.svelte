<script lang="ts">
  import { dapi } from '../../lib/destiny/api';
  import { dst, loadStatus } from '../../lib/destiny/store.svelte';
  import { openSettings, toast } from '../../lib/stores.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { errText } from '../../lib/errors';

  let waiting = $state(false);
  let code = $state('');
  const missing = $derived(dst.status?.auth.missing ?? []);

  async function login() {
    try {
      await dapi.login();
      waiting = true;
    } catch (e) {
      toast(errText(e));
      await loadStatus();
    }
  }
  async function submitCode() {
    try {
      await dapi.loginCode(code);
      code = '';
      await loadStatus();
    } catch (e) {
      toast(errText(e));
    }
  }
</script>

<div class="wrap">
  <div class="card box">
    <h2>{t('login.title')}</h2>
    <p class="hint">{t('login.text')}</p>

    {#if missing.length}
      <div class="warnbox">
        <strong>{t('login.missing_title')}</strong>
        <p class="hint">{t('login.missing_text', { url: dst.status?.redirect ?? '' })}</p>
        <button class="btn2" onclick={() => openSettings('destiny')}>{t('login.to_settings')}</button>
      </div>
    {:else}
      <button class="btn big" onclick={login}>{t('login.button')}</button>
      {#if waiting}
        <div class="manual">
          <p class="hint">{t('login.waiting')}</p>
          <div class="row">
            <input class="inp" placeholder={t('login.code_ph')} bind:value={code} onkeydown={(e) => e.key === 'Enter' && code && submitCode()} />
            <button class="btn2" disabled={!code} onclick={submitCode}>{t('login.code_btn')}</button>
          </div>
        </div>
      {/if}
    {/if}
    <p class="hint small">{t('login.privacy')}</p>
  </div>
</div>

<style>
  .wrap { padding: 48px 32px; display: grid; place-items: start center; }
  .box { max-width: 620px; width: 100%; display: flex; flex-direction: column; gap: 16px; padding: 28px; }
  .big { font-size: 18px; padding: 14px 24px; align-self: flex-start; }
  .warnbox { border: 1px solid var(--action); border-radius: 10px; padding: 14px; display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
  .warnbox strong { color: var(--text-strong); }
  .manual { display: flex; flex-direction: column; gap: 8px; }
  .manual .inp { flex: 1; }
  .small { font-size: 13px; }
</style>
