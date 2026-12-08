<script lang="ts">
  /** Werkzeuge fremder Seiten: eingebettet (iframe) oder im eigenen Multi-Link-Fenster */
  import { api } from '../api';
  import { t } from '../i18n/index.svelte';
  import type { ToolSet } from '../tools';

  let { set }: { set: ToolSet } = $props();

  const embedded = $derived(set.items.filter((i) => !(set.window || i.window)));
  const windowed = $derived(set.items.filter((i) => set.window || i.window));
  let key = $state('');
  const tool = $derived(embedded.find((i) => i.key === key) ?? embedded[0]);
  const openWin = (url: string, k: string) => api.openToolWindow(url, `${set.credit.split(',')[0]} – ${t('tool.' + k)}`);
</script>

{#if embedded.length}
  <div class="head">
    <div class="seg wrap">
      {#each embedded as it (it.key)}
        <button class="btn2" class:active={tool?.key === it.key} onclick={() => (key = it.key)}>{t('tool.' + it.key)}</button>
      {/each}
    </div>
    <div class="seg end">
      <span class="hint">{t('tool.credit', { name: set.credit })}</span>
      {#if tool}<button class="btn2" onclick={() => api.openUrl(tool.url)}>{t('tool.open')} ↗</button>{/if}
    </div>
  </div>
{/if}

{#if windowed.length}
  {#if !embedded.length}
    <div class="head"><p class="hint">{t('tool.window_hint', { name: set.credit })}</p><span class="hint">{t('tool.credit', { name: set.credit })}</span></div>
  {:else}
    <div class="winrow"><span class="hint">{t('tool.in_window')}</span>
      {#each windowed as it (it.key)}<button class="btn2" onclick={() => openWin(it.url, it.key)}>{t('tool.' + it.key)} ↗</button>{/each}
    </div>
  {/if}
  {#if !embedded.length}
    <div class="grid">
      {#each windowed as it (it.key)}
        <button class="card tcard" onclick={() => openWin(it.url, it.key)}><span>{t('tool.' + it.key)}</span><span class="hint">↗</span></button>
      {/each}
    </div>
  {/if}
{/if}

{#if tool}
  {#key tool.url}
    <iframe
      class="frame"
      src={tool.url}
      title={t('tool.' + tool.key)}
      sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox"
      referrerpolicy="no-referrer"
    ></iframe>
  {/key}
{/if}
<p class="hint small">{t('tool.offline', { host: set.host })}</p>

<style>
  .head { display: flex; align-items: flex-start; gap: 12px; justify-content: space-between; margin-bottom: 10px; }
  .seg { display: flex; gap: 8px; }
  .seg.wrap { flex-wrap: wrap; flex: 1 1 0; min-width: 0; }
  .seg.end { flex: 0 1 auto; max-width: 38%; flex-wrap: wrap; justify-content: flex-end; align-items: center; text-align: right; }
  .winrow { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; margin-bottom: 10px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 10px; margin: 8px 0; }
  .tcard { display: flex; justify-content: space-between; align-items: center; padding: 14px 16px; cursor: pointer; text-align: left; color: inherit; font: inherit; }
  .tcard:hover { border-color: var(--accent); }
  .frame { width: 100%; height: max(620px, calc(100vh - 330px)); border: 1px solid var(--line); border-radius: var(--radius); background: #fff; }
  .small { font-size: 13px; margin-top: 6px; }
</style>
