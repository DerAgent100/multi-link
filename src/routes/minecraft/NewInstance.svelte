<script lang="ts">
  /** Dialog: neue Instanz mit Minecraft-Version und Modloader */
  import { onMount } from 'svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { errText } from '../../lib/errors';
  import { mcapi, LOADERS, LOADER_NAMES, type Loader, type VersionEntry } from '../../lib/minecraft/api';
  import { mc, loadOverview } from '../../lib/minecraft/store.svelte';

  let { onclose }: { onclose: () => void } = $props();

  let name = $state('');
  let versions = $state<VersionEntry[]>([]);
  let snapshots = $state(false);
  let mcVersion = $state('');
  let loader = $state<Loader>('fabric');
  let loaderVersions = $state<string[]>([]);
  let loaderVersion = $state('');
  let loadingLoader = $state(false);
  let error = $state('');
  let saving = $state(false);

  async function loadVersions() {
    try {
      versions = await mcapi.versions(snapshots);
      if (!versions.some((v) => v.id === mcVersion)) mcVersion = versions.find((v) => v.type === 'release')?.id ?? versions[0]?.id ?? '';
    } catch (e) {
      error = errText(e);
    }
  }
  onMount(loadVersions);

  // Loader-Versionen nachladen, wenn sich Version oder Loader ändert
  $effect(() => {
    const [l, v] = [loader, mcVersion];
    loaderVersions = [];
    loaderVersion = '';
    if (l === 'vanilla' || !v) return;
    loadingLoader = true;
    mcapi
      .loaderVersions(l, v)
      .then((list) => {
        if (loader !== l || mcVersion !== v) return;
        loaderVersions = list;
        loaderVersion = list[0] ?? '';
      })
      .catch(() => (loaderVersions = []))
      .finally(() => (loadingLoader = false));
  });

  const unavailable = $derived(loader !== 'vanilla' && !loadingLoader && loaderVersions.length === 0);

  async function create() {
    saving = true;
    error = '';
    try {
      const inst = await mcapi.create(name, mcVersion, loader, loader === 'vanilla' ? '' : loaderVersion);
      await loadOverview();
      mc.selected = inst.id;
      onclose();
    } catch (e) {
      error = errText(e);
    } finally {
      saving = false;
    }
  }
</script>

<div class="modal-bg" role="presentation">
  <div class="modal" role="dialog" aria-modal="true" aria-label={t('mc.new_instance')}>
    <h2>{t('mc.new_instance')}</h2>
    <label class="fld"><span>{t('mc.name')}</span>
      <input class="inp" bind:value={name} placeholder={`${LOADER_NAMES[loader]} ${mcVersion}`} />
    </label>
    <div class="fld"><span>{t('mc.loader')}</span>
      <div class="seg">
        {#each LOADERS as l}
          <button class:on={loader === l} onclick={() => (loader = l)}>{LOADER_NAMES[l]}</button>
        {/each}
      </div>
    </div>
    <div class="two">
      <label class="fld"><span>{t('mc.version')}</span>
        <select class="inp" bind:value={mcVersion}>
          {#each versions as v}<option value={v.id}>{v.id}{v.type === 'snapshot' ? ' (Snapshot)' : ''}</option>{/each}
        </select>
      </label>
      <label class="fld"><span>{t('mc.loader_version')}</span>
        <select class="inp" bind:value={loaderVersion} disabled={loader === 'vanilla' || loadingLoader || unavailable}>
          {#if loader === 'vanilla'}<option value="">–</option>
          {:else if loadingLoader}<option value="">{t('loading')}</option>
          {:else}{#each loaderVersions as lv, i}<option value={lv}>{lv}{i === 0 ? ` (${t('mc.newest')})` : ''}</option>{/each}{/if}
        </select>
      </label>
    </div>
    <label class="chk"><input type="checkbox" bind:checked={snapshots} onchange={loadVersions} /> {t('mc.show_snapshots')}</label>
    {#if unavailable}<p class="warnline">{t('mc.loader_unavailable', { loader: LOADER_NAMES[loader], v: mcVersion })}</p>{/if}
    {#if error}<p class="err">{error}</p>{/if}
    <p class="hint small">{t('mc.new_hint')}</p>
    <div class="btns">
      <button class="btn2" onclick={onclose}>{t('cancel')}</button>
      <button class="go" onclick={create} disabled={saving || !mcVersion || unavailable || loadingLoader}>{t('mc.create')}</button>
    </div>
  </div>
</div>

<style>
  .modal-bg { position: fixed; inset: 0; background: rgba(0, 0, 0, .55); display: grid; place-items: center; z-index: 100; }
  .modal { width: 560px; background: var(--card); border: 1px solid #3b4785; border-radius: 14px; padding: 22px; display: flex; flex-direction: column; gap: 14px; }
  .modal h2 { font-size: 24px; }
  .fld { display: flex; flex-direction: column; gap: 6px; font-size: 14px; color: var(--muted); }
  .fld .inp { min-width: 0; width: 100%; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .seg { display: flex; border: 1px solid #2a2f58; border-radius: 8px; overflow: hidden; }
  .seg button { flex: 1; padding: 8px 0; font-size: 15px; color: var(--muted); }
  .seg button.on { background: rgba(111, 191, 63, .16); color: var(--text-strong); }
  .chk { display: flex; gap: 8px; align-items: center; font-size: 14px; color: var(--muted); }
  .warnline { color: #e8c36a; font-size: 14px; }
  .err { color: #ffb4a8; font-size: 14px; }
  .small { font-size: 13px; }
  .btns { display: flex; justify-content: flex-end; gap: 10px; }
  .go { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 9px 20px; }
</style>
