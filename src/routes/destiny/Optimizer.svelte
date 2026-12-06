<script lang="ts">
  import { dapi } from '../../lib/destiny/api';
  import { dst, itemById, loadLoadouts } from '../../lib/destiny/store.svelte';
  import type { OptOutput } from '../../lib/destiny/types';
  import { toast } from '../../lib/stores.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { errText } from '../../lib/errors';
  import ItemTile from './ItemTile.svelte';

  const chars = $derived(dst.inv?.characters ?? []);
  let classType = $state(0);
  let mins = $state([0, 0, 0, 0, 0, 0]);
  let exotic = $state<string>('any');
  let useMods = $state(true);
  let noJunk = $state(true);
  let out = $state<OptOutput | null>(null);
  let busy = $state(false);
  let sortCol = $state(-1);

  $effect(() => {
    if (chars.length && !chars.some((c) => c.class_type === classType)) classType = chars[0].class_type;
  });

  const exotics = $derived(
    [...new Map((dst.inv?.items ?? []).filter((i) => i.item_type === 2 && i.tier === 6 && (i.class_type === classType || i.class_type === 3)).map((i) => [i.hash, i])).values()]
      .sort((a, b) => a.name.localeCompare(b.name)),
  );

  async function run() {
    busy = true;
    try {
      const exclude = noJunk ? Object.entries(dst.tags).filter(([, v]) => v.tag === 'junk').map(([k]) => k) : [];
      out = await dapi.optimize({
        class_type: classType,
        mins: mins.map((m) => Math.max(0, Math.min(200, Number(m) || 0))),
        exotic: exotic === 'any' ? null : exotic === 'none' ? 0 : Number(exotic),
        use_mods: useMods,
        exclude,
        limit: 200,
      });
    } catch (e) {
      toast(errText(e));
    }
    busy = false;
  }

  const rows = $derived.by(() => {
    const r = [...(out?.results ?? [])];
    if (sortCol >= 0) r.sort((a, b) => b.stats[sortCol] - a.stats[sortCol] || b.total - a.total);
    return r;
  });

  async function save(items: string[]) {
    const name = `${t('dp.optimizer')} ${new Date().toLocaleDateString()}`;
    await dapi.saveLoadout({
      id: 0, version: 2, name, class_type: classType, created: 0,
      items: items.map((id) => ({ id, hash: itemById(id)?.hash ?? 0, equip: true })),
    });
    await loadLoadouts(2);
    toast(t('opt.saved', { name }));
  }
  const STAT = [0, 1, 2, 3, 4, 5];
</script>

<div class="page">
  <div class="row">
    <h1>{t('dp.optimizer')}</h1>
    <div class="row">
      {#each chars as c}
        <button class="btn2" class:active={classType === c.class_type} onclick={() => (classType = c.class_type)}>{t('class.' + c.class_type)}</button>
      {/each}
    </div>
  </div>

  <div class="card filters">
    {#each STAT as k}
      <label class="pill"><span>{t('opt.s' + k)} ≥</span><input type="number" min="0" max="200" step="10" bind:value={mins[k]} /></label>
    {/each}
    <label class="pill wide">
      <span>Exotic</span>
      <select bind:value={exotic}>
        <option value="any">{t('opt.any')}</option>
        <option value="none">{t('opt.none')}</option>
        {#each exotics as e}<option value={String(e.hash)}>{e.name}</option>{/each}
      </select>
    </label>
    <label class="chk"><input type="checkbox" bind:checked={useMods} /> {t('opt.mods')}</label>
    <label class="chk"><input type="checkbox" bind:checked={noJunk} /> {t('opt.nojunk')}</label>
    <button class="btn" disabled={busy || !dst.inv} onclick={run}>{busy ? t('loading') : t('opt.run')}</button>
  </div>

  {#if out}
    <p class="hint">{t('opt.summary', { c: out.checked.toLocaleString(), m: out.matching.toLocaleString() })}</p>
    <div class="card tablewrap">
      <table>
        <thead>
          <tr>
            <th>Items</th>
            {#each STAT as k}<th><button class:on={sortCol === k} onclick={() => (sortCol = sortCol === k ? -1 : k)}>{t('opt.s' + k)}</button></th>{/each}
            <th><button class:on={sortCol === -1} onclick={() => (sortCol = -1)}>{t('opt.total')} ▾</button></th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each rows as r}
            <tr>
              <td><div class="items">{#each r.items as id}{@const it = itemById(id)}{#if it}<ItemTile item={it} size={36} />{/if}{/each}</div></td>
              {#each STAT as k}
                <td class="n" class:hit={mins[k] > 0 && r.stats[k] >= mins[k]}>{r.stats[k]}{#if r.mods[k]}<small> +{r.mods[k]}M</small>{/if}</td>
              {/each}
              <td class="n strong">{r.total}</td>
              <td><button class="btn2 small" onclick={() => save(r.items)}>{t('opt.save')}</button></td>
            </tr>
          {:else}
            <tr><td colspan="9" class="empty">{t('opt.no_results')}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <p class="hint">{t('opt.intro')}</p>
  {/if}
</div>

<style>
  .page { padding: 24px 28px; display: flex; flex-direction: column; gap: 14px; }
  .filters { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .pill { display: flex; align-items: center; gap: 6px; border: 1px solid #333a66; border-radius: 999px; padding: 4px 6px 4px 12px; font-size: 14px; }
  .pill input, .pill select { background: var(--bg-deep); border: 1px solid #2a2f58; border-radius: 999px; color: var(--accent); font-family: var(--font-num); font-size: 13px; padding: 3px 8px; width: 64px; }
  .pill select { width: auto; max-width: 220px; font-family: var(--font); color: #fff; }
  .chk { display: flex; gap: 6px; align-items: center; font-size: 14px; color: var(--muted); }
  .tablewrap { padding: 4px 12px; overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; }
  th, td { padding: 8px; text-align: left; border-bottom: 1px solid var(--line-soft); }
  th { font-size: 11px; letter-spacing: .1em; text-transform: uppercase; color: var(--muted); font-weight: 600; }
  th button { color: inherit; font-size: inherit; letter-spacing: inherit; text-transform: inherit; font-weight: inherit; }
  th button.on { color: var(--accent); }
  td.n { font-family: var(--font-num); font-size: 14px; }
  td.n small { color: var(--muted); font-size: 10px; }
  td.hit { color: var(--ok); }
  td.strong { color: #fff; }
  .items { display: flex; gap: 3px; }
  .small { font-size: 13px; padding: 4px 9px; }
</style>
