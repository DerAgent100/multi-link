<script lang="ts">
  /** Kontowahl oben in der Minecraft-Spalte + Anmeldung per Gerätecode */
  import { onDestroy } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { api } from '../../lib/api';
  import { t } from '../../lib/i18n/index.svelte';
  import { toast } from '../../lib/stores.svelte';
  import { errText } from '../../lib/errors';
  import { mcapi, headUrl, type DeviceCode } from '../../lib/minecraft/api';
  import { mc, loadOverview } from '../../lib/minecraft/store.svelte';

  let open = $state(false);
  let login = $state<DeviceCode | null>(null);
  let loginError = $state('');
  let starting = $state(false);
  let un: UnlistenFn | null = null;

  const accounts = $derived(mc.ov?.accounts ?? []);
  const active = $derived(accounts.find((a) => a.uuid === mc.ov?.active) ?? accounts[0]);

  async function startLogin() {
    open = false;
    loginError = '';
    if (!mc.ov?.client_id_set) {
      mc.page = 'settings';
      toast(t('mc.need_client_id'));
      return;
    }
    starting = true;
    try {
      un ??= await listen<{ ok: boolean; name?: string; error?: string }>('mc-login', (e) => {
        if (e.payload.ok) {
          toast(t('mc.login_ok', { name: e.payload.name ?? '' }));
          login = null;
          loadOverview();
        } else if (e.payload.error !== 'abgebrochen') {
          loginError = e.payload.error ?? '';
        }
      });
      login = await mcapi.loginStart();
    } catch (e) {
      loginError = errText(e);
      login = { user_code: '', verification_uri: '', expires_in: 0 };
    } finally {
      starting = false;
    }
  }
  async function cancel() {
    await mcapi.loginCancel();
    login = null;
  }
  async function choose(uuid: string) {
    open = false;
    await mcapi.setActive(uuid);
    await loadOverview();
  }
  async function remove(uuid: string, name: string) {
    if (!confirm(t('mc.remove_account_q', { name }))) return;
    await mcapi.removeAccount(uuid);
    await loadOverview();
  }
  function copy() {
    if (login?.user_code) navigator.clipboard?.writeText(login.user_code).then(() => toast(t('mc.copied')));
  }
  onDestroy(() => un?.());
</script>

<div class="acc-wrap">
  <button class="acc" onclick={() => (open = !open)} aria-expanded={open}>
    {#if active}
      <img class="head" src={headUrl(active.uuid)} alt="" />
      <span class="who"><span class="n">{active.name}</span><span class="s">{t('mc.switch')} ▾</span></span>
    {:else if mc.ov?.launch_via === 'official'}
      <span class="head none">⛏</span>
      <span class="who"><span class="n">{t('mc.via_official')}</span><span class="s">{t('mc.via_official_sub')}</span></span>
    {:else}
      <span class="head none">＋</span>
      <span class="who"><span class="n">{t('mc.no_account')}</span><span class="s">{t('mc.add_account')}</span></span>
    {/if}
  </button>
  {#if open}
    <div class="menu" role="menu">
      {#each accounts as a (a.uuid)}
        <div class="item" class:on={a.uuid === active?.uuid}>
          <button class="pick" onclick={() => choose(a.uuid)}><img class="head sm" src={headUrl(a.uuid, 24)} alt="" />{a.name}</button>
          <button class="x" title={t('mc.remove_account')} onclick={() => remove(a.uuid, a.name)}>✕</button>
        </div>
      {/each}
      <button class="add" onclick={startLogin} disabled={starting}>＋ {t('mc.add_account')}</button>
    </div>
  {/if}
</div>

{#if login}
  <div class="modal-bg" role="presentation">
    <div class="modal" role="dialog" aria-modal="true" aria-label={t('mc.login_title')}>
      <h2>{t('mc.login_title')}</h2>
      {#if loginError}
        <p class="err">{loginError}</p>
        <div class="btns"><button class="btn2" onclick={cancel}>{t('close')}</button></div>
      {:else}
        <p>{t('mc.login_step1')}</p>
        <button class="link" onclick={() => api.openUrl(login!.verification_uri)}>{login.verification_uri} ↗</button>
        <p>{t('mc.login_step2')}</p>
        <button class="code" onclick={copy} title={t('mc.copy')}>{login.user_code}</button>
        <p class="hint">⏳ {t('mc.login_wait')}</p>
        <div class="btns"><button class="btn2" onclick={cancel}>{t('cancel')}</button></div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .acc-wrap { position: relative; }
  .acc { display: flex; gap: 9px; align-items: center; width: 100%; background: var(--card); border: 1px solid var(--line); border-radius: 10px; padding: 8px; text-align: left; }
  .acc:hover { border-color: #3b4785; }
  .head { width: 30px; height: 30px; border-radius: 6px; image-rendering: pixelated; flex: none; background: #1c2350; }
  .head.sm { width: 22px; height: 22px; border-radius: 4px; }
  .head.none { display: grid; place-items: center; color: var(--muted); }
  .who { display: flex; flex-direction: column; min-width: 0; }
  .n { color: var(--text-strong); font-size: 15px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .s { color: var(--muted); font-size: 12px; }
  .menu { position: absolute; left: 0; right: 0; top: calc(100% + 6px); z-index: 30; background: var(--card); border: 1px solid #3b4785; border-radius: 10px; padding: 6px; display: flex; flex-direction: column; gap: 2px; box-shadow: 0 16px 40px rgba(0, 0, 0, .5); }
  .item { display: flex; align-items: center; border-radius: 7px; }
  .item.on { background: #161b3a; }
  .pick { flex: 1; display: flex; align-items: center; gap: 8px; padding: 6px 8px; color: var(--text); font-size: 14px; text-align: left; }
  .x { color: var(--muted); padding: 4px 8px; font-size: 12px; }
  .x:hover { color: #ff8a7a; }
  .add { padding: 7px 8px; color: #8fd59a; font-size: 14px; text-align: left; border-top: 1px solid var(--line); margin-top: 2px; }
  .modal-bg { position: fixed; inset: 0; background: rgba(0, 0, 0, .55); display: grid; place-items: center; z-index: 100; }
  .modal { width: 440px; background: var(--card); border: 1px solid #3b4785; border-radius: 14px; padding: 22px; display: flex; flex-direction: column; gap: 10px; }
  .modal h2 { font-family: var(--font-head); font-size: 22px; color: var(--text-strong); }
  .link { color: var(--accent); font-size: 15px; text-align: left; }
  .code { font-family: var(--font-num); font-size: 30px; letter-spacing: 4px; color: var(--text-strong); background: #0c0f1d; border: 1px dashed #3b4785; border-radius: 10px; padding: 12px; }
  .err { color: #ffb4a8; line-height: 1.45; }
  .btns { display: flex; justify-content: flex-end; }
</style>
