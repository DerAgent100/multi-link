<script lang="ts">
  /** Instanzen aus der CurseForge-App und der Modrinth App übernehmen (werden kopiert) */
  import { onMount } from 'svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { toast } from '../../lib/stores.svelte';
  import { errText } from '../../lib/errors';
  import { mcapi, LOADER_NAMES, type Importable } from '../../lib/minecraft/api';
  import { mc, loadOverview } from '../../lib/minecraft/store.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let items = $state<Importable[] | null>(null);
  let busy = $state('');

  onMount(async () => {
    items = await mcapi.importable().catch(() => []);
  });

  async function run(i: Importable) {
    busy = i.path;
    try {
      const inst = await mcapi.importInstance(i.path);
      await loadOverview();
      mc.selected = inst.id;
      toast(t('mc.imported', { name: inst.name }));
      onclose();
    } catch (e) {
      toast(errText(e));
    } finally {
      busy = '';
    }
  }
</script>

<div class="modal-bg" role="presentation">
  <div class="modal" role="dialog" aria-modal="true" aria-label={t('mc.import')}>
    <h2>{t('mc.import')}</h2>
    <p class="hint">{t('mc.import_hint')}</p>
    <div class="list scroll">
      {#if items === null}<p class="hint">{t('loading')}</p>
      {:else}
        {#each items as i (i.path)}
          <div class="it">
            <span class="src src-{i.source}">{i.source === 'modrinth' ? 'Modrinth App' : 'CurseForge'}</span>
            <div class="nm"><div class="tt">{i.name}</div><div class="hint small">{LOADER_NAMES[i.loader] ?? i.loader} {i.loader_version} · {i.mc_version} · {i.mods} {t('mct.mods')}</div></div>
            <button class="go" disabled={!!busy} onclick={() => run(i)}>{busy === i.path ? t('mc.copying') : t('mc.import_one')}</button>
          </div>
        {:else}
          <p class="hint">{t('mc.import_none')}</p>
        {/each}
      {/if}
    </div>
    <div class="btns"><button class="btn2" onclick={onclose}>{t('close')}</button></div>
  </div>
</div>

<style>
  .modal-bg { position: fixed; inset: 0; background: rgba(0, 0, 0, .55); display: grid; place-items: center; z-index: 100; }
  .modal { width: 640px; max-height: 80vh; background: var(--card); border: 1px solid #3b4785; border-radius: 14px; padding: 22px; display: flex; flex-direction: column; gap: 12px; }
  .modal h2 { font-size: 22px; }
  .list { display: flex; flex-direction: column; gap: 6px; max-height: 55vh; }
  .it { display: flex; align-items: center; gap: 12px; padding: 9px 4px; border-bottom: 1px solid var(--line-soft); }
  .nm { flex: 1; min-width: 0; }
  .tt { color: var(--text-strong); font-size: 16px; }
  .small { font-size: 13px; }
  .src { font-size: 11px; padding: 2px 7px; border-radius: 5px; flex: none; }
  .src-modrinth { background: #13301f; color: #5ee08c; }
  .src-curseforge { background: #33190f; color: #f48a52; }
  .go { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 7px 14px; font-size: 14px; }
  .btns { display: flex; justify-content: flex-end; }
</style>
