<script lang="ts">
  /** Dateien, die der Nutzer selbst laden muss (CurseForge-Autoren erlauben keinen Download über andere Programme) */
  import { api } from '../../lib/api';
  import { t } from '../../lib/i18n/index.svelte';
  import type { Manual } from '../../lib/minecraft/api';

  let { items, folder, onclose }: { items: Manual[]; folder?: () => void; onclose: () => void } = $props();
</script>

<div class="modal-bg" role="presentation">
  <div class="modal" role="dialog" aria-modal="true" aria-label={t('mc.manual_title')}>
    <h2>{t('mc.manual_title')}</h2>
    <p class="hint">{t('mc.manual_text')}</p>
    <div class="list scroll">
      {#each items as m}
        <div class="it">
          <div class="nm"><div class="tt">{m.title}</div><div class="hint fn">{m.filename}</div></div>
          <button class="btn2" onclick={() => api.openUrl(m.url)}>{t('mc.manual_open')} ↗</button>
        </div>
      {/each}
    </div>
    <div class="btns">
      {#if folder}<button class="btn2" onclick={folder}>📁 {t('mc.open_folder')}</button>{/if}
      <button class="btn2" onclick={onclose}>{t('close')}</button>
    </div>
  </div>
</div>

<style>
  .modal-bg { position: fixed; inset: 0; background: rgba(0, 0, 0, .55); display: grid; place-items: center; z-index: 100; }
  .modal { width: 600px; max-height: 80vh; background: var(--card); border: 1px solid #3b4785; border-radius: 14px; padding: 22px; display: flex; flex-direction: column; gap: 12px; }
  .modal h2 { font-size: 22px; }
  .list { display: flex; flex-direction: column; gap: 6px; max-height: 50vh; }
  .it { display: flex; align-items: center; gap: 10px; padding: 8px 4px; border-bottom: 1px solid var(--line-soft); }
  .nm { flex: 1; min-width: 0; }
  .tt { color: var(--text-strong); }
  .fn { font-family: var(--font-num); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .btns { display: flex; justify-content: flex-end; gap: 10px; }
</style>
