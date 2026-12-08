<script lang="ts">
  /** Instanzen: Liste links, Details der gewählten Instanz rechts */
  import { t } from '../../lib/i18n/index.svelte';
  import { mcapi, LOADER_NAMES } from '../../lib/minecraft/api';
  import { mc, busy, progressText, selectedInstance } from '../../lib/minecraft/store.svelte';
  import NewInstance from './NewInstance.svelte';
  import InstanceDetail from './InstanceDetail.svelte';
  import ImportDialog from './ImportDialog.svelte';

  let query = $state('');
  let creating = $state(false);
  let importing = $state(false);
  const list = $derived(
    (mc.ov?.instances ?? []).filter((i) => !query || i.name.toLowerCase().includes(query.toLowerCase())),
  );
  const sel = $derived(selectedInstance());
</script>

<div class="wrap">
  <div class="top">
    <h1>{t('mcp.instances')}</h1>
    <span class="sp"></span>
    <button class="btn2" onclick={() => mcapi.openFolder('')}>📁 {t('mc.open_root')}</button>
    <button class="btn2" onclick={() => (importing = true)}>⇩ {t('mc.import')}</button>
    <button class="btn2" onclick={() => { mc.discoverKind = 'modpacks'; mc.page = 'discover'; }}>📦 {t('mc.modpack')}</button>
    <button class="btn2" onclick={() => (creating = true)}>＋ {t('mc.new_instance')}</button>
  </div>

  {#if !mc.ov}
    <p class="hint">{t('loading')}</p>
  {:else if mc.ov.instances.length === 0}
    <div class="card empty-state">
      <h3>{t('mc.empty_title')}</h3>
      <p class="hint">{t('mc.empty_hint')}</p>
      <button class="go" onclick={() => (creating = true)}>＋ {t('mc.new_instance')}</button>
    </div>
  {:else}
    <div class="split">
      <div class="list scroll">
        <input class="inp search" placeholder={t('mc.search_instances')} bind:value={query} />
        {#each list as i (i.id)}
          {@const run = mc.ov.running.includes(i.id)}
          <button class="li" class:sel={i.id === mc.selected} onclick={() => (mc.selected = i.id)}>
            <span class="icon" style:background={i.color}>{i.name.slice(0, 1).toUpperCase()}</span>
            <span class="txt">
              <span class="t">{i.name}</span>
              {#if run}<span class="sub ok">● {t('mc.running')}</span>
              {:else if busy(i.id)}<span class="sub">{progressText(mc.progress[i.id], t)}</span>
              {:else}<span class="sub">{LOADER_NAMES[i.loader]} {i.mc_version}{i.installed ? '' : ` · ${t('mc.not_installed')}`}</span>{/if}
            </span>
          </button>
        {/each}
      </div>
      {#if sel}
        {#key sel.id}<InstanceDetail inst={sel} />{/key}
      {/if}
    </div>
  {/if}
</div>

{#if creating}<NewInstance onclose={() => (creating = false)} />{/if}
{#if importing}<ImportDialog onclose={() => (importing = false)} />{/if}

<style>
  .wrap { height: 100%; display: flex; flex-direction: column; gap: 16px; padding: 22px 26px; }
  .top { display: flex; align-items: center; gap: 10px; }
  .top h1 { font-size: 32px; }
  .sp { flex: 1; }
  .split { display: flex; gap: 16px; flex: 1; min-height: 0; }
  .list { width: 300px; flex: none; display: flex; flex-direction: column; gap: 4px; padding-right: 4px; }
  .search { min-width: 0; width: 100%; margin-bottom: 6px; font-family: var(--font); }
  .li { display: flex; gap: 10px; align-items: center; padding: 9px 10px; border-radius: 10px; border: 1px solid transparent; text-align: left; }
  .li:hover { background: rgba(255, 255, 255, .03); }
  .li.sel { background: var(--card); border-color: #3a7a2a; }
  .icon { width: 38px; height: 38px; border-radius: 9px; flex: none; display: grid; place-items: center; font-family: var(--font-head); font-weight: 700; font-size: 18px; color: #0b1a05; }
  .txt { display: flex; flex-direction: column; min-width: 0; }
  .t { color: var(--text-strong); font-size: 16px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { color: var(--muted); font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub.ok { color: #8fd59a; }
  .empty-state { max-width: 520px; display: flex; flex-direction: column; gap: 12px; align-items: flex-start; }
  .go { background: #6fbf3f; color: #0b1a05; font-weight: 700; border-radius: 8px; padding: 9px 20px; }
</style>
