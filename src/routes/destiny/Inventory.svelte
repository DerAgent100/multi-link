<script lang="ts">
  import { dst, loadInventory, matcher, moveItem, itemById } from '../../lib/destiny/store.svelte';
  import { B, WEAPON_BUCKETS, ARMOR_BUCKETS, type DItem, type DCharacter } from '../../lib/destiny/types';
  import { app, saveSettings, toast } from '../../lib/stores.svelte';
  import { t, ago } from '../../lib/i18n/index.svelte';
  import { errText } from '../../lib/errors';
  import ItemTile from './ItemTile.svelte';
  import Toggle from '../../lib/components/Toggle.svelte';

  const s = $derived(app.settings!);
  const inv = $derived(dst.inv);
  const v = $derived(dst.invVersion || 2);
  const match = $derived.by(() => { dst.query; dst.tags; inv; return matcher(); });
  const view = $derived(s.destiny_view === 'buckets' ? 'buckets' : 'columns');

  // Fächer für die Spaltenansicht (D2 feste Reihenfolge, D1 aus den Daten)
  const charBuckets = $derived(
    v === 2
      ? [B.SUBCLASS, ...WEAPON_BUCKETS, ...ARMOR_BUCKETS, B.GHOST, B.VEHICLE, B.SHIP].filter((b) => inv?.buckets.some((x) => x.hash === b))
      : (inv?.buckets ?? []).map((b) => b.hash),
  );
  const bucketName = (h: number) => inv?.buckets.find((b) => b.hash === h)?.name ?? '';
  let bucketTab = $state<number>(B.KINETIC);

  const itemsOf = (owner: string, bucket: number) =>
    (inv?.items ?? []).filter((i) => i.owner === owner && i.bucket === bucket && !i.postmaster).sort((a, b) => b.power - a.power);
  const postmaster = (owner: string) => (inv?.items ?? []).filter((i) => i.owner === owner && i.postmaster);
  const vaultGroups = $derived.by(() => {
    const all = (inv?.items ?? []).filter((i) => i.owner === 'vault');
    const sort = (l: DItem[]) => l.sort((a, b) => a.bucket - b.bucket || b.power - a.power);
    return [
      { key: 'd.weapons', items: sort(all.filter((i) => i.item_type === 3)) },
      { key: 'd.armor', items: sort(all.filter((i) => i.item_type === 2)) },
      { key: 'd.other', items: sort(all.filter((i) => i.item_type !== 2 && i.item_type !== 3)) },
    ].filter((g) => g.items.length);
  });
  const matchCount = $derived(dst.query ? (inv?.items ?? []).filter(match).length : 0);

  // Ziehen und Ablegen
  let over = $state('');
  function allow(e: DragEvent, key: string) {
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'move';
    over = key;
  }
  async function drop(e: DragEvent, target: string, equip = false) {
    e.preventDefault();
    over = '';
    const id = e.dataTransfer?.getData('text/plain');
    const item = id ? itemById(id) : undefined;
    if (!item) return;
    if (item.owner === target && !equip) return;
    const err = await moveItem(item, target, equip);
    if (err) toast(errText(err));
  }

  function className(c: DCharacter) {
    return t('class.' + c.class_type);
  }
  async function setFarming(on: boolean) {
    await saveSettings({ ...s, destiny_farming: on });
    toast(on ? t('d.farming_on') : t('d.farming_off'));
  }
</script>

{#if !inv}
  <div class="empty">{dst.loading ? t('d.loading_inv') : dst.error ? errText(dst.error) : t('loading')}</div>
{:else}
  <div class="top">
    <div class="searchbox">
      <input class="search" placeholder={t('d.search_ph')} bind:value={dst.query} spellcheck="false" />
      {#if dst.query}<span class="count">{matchCount}</span><button class="clear" onclick={() => (dst.query = '')} aria-label={t('d.clear')}>✕</button>{/if}
    </div>
    <div class="seg">
      <button class:on={view === 'columns'} onclick={() => saveSettings({ ...s, destiny_view: 'columns' })}>{t('d.view_columns')}</button>
      <button class:on={view === 'buckets'} onclick={() => saveSettings({ ...s, destiny_view: 'buckets' })}>{t('d.view_buckets')}</button>
    </div>
    {#if v === 2}
      <label class="farm"><Toggle checked={s.destiny_farming} onchange={setFarming} label={t('d.farming')} />{t('d.farming')}</label>
    {/if}
    <span class="lbl">{t('d.vault')} {inv.vault_used}/{inv.vault_max}</span>
    <button class="btn2" disabled={dst.loading} onclick={() => loadInventory(v, true)}>⟳ {ago(inv.fetched_at)}</button>
  </div>
  {#if dst.busy}<div class="busy">{t('d.busy', { n: dst.busy })}</div>{/if}

  {#if view === 'columns'}
    <div class="cols" style:--n={inv.characters.length} style:--rows={charBuckets.length + 2}>
      {#each inv.characters as c, ci (c.id)}
        <div class="chead" style:grid-column={ci + 1} style:grid-row={1} style:background-image={c.emblem_bg ? `url(${c.emblem_bg})` : ''}>
          <span class="cname">{className(c)}</span><span class="cpow">◆ {c.light}</span>
        </div>
        {#each charBuckets as b, bi}
          {@const list = itemsOf(c.id, b)}
          {@const eq = list.find((i) => i.equipped)}
          <div class="bucket" style:grid-column={ci + 1} style:grid-row={bi + 2} class:over={over === c.id + b} role="list" ondragover={(e) => allow(e, c.id + b)} ondragleave={() => (over = '')} ondrop={(e) => drop(e, c.id)}>
            <span class="lbl blabel">{ci === 0 ? bucketName(b) : ' '}</span>
            <div class="eq" role="listitem" ondragover={(e) => allow(e, c.id + b)} ondrop={(e) => { e.stopPropagation(); drop(e, c.id, true); }}>
              {#if eq}<ItemTile item={eq} size={56} dim={!match(eq)} />{:else}<div class="slot"></div>{/if}
            </div>
            <div class="rest">
              {#each list.filter((i) => !i.equipped) as it (it.id)}<ItemTile item={it} size={44} dim={!match(it)} />{/each}
            </div>
          </div>
        {/each}
        {#if postmaster(c.id).length}
          <div class="pm" style:grid-column={ci + 1} style:grid-row={charBuckets.length + 2}>
            <span class="lbl">{t('d.postmaster')} ({postmaster(c.id).length}/21)</span>
            <div class="rest">{#each postmaster(c.id) as it (it.id)}<ItemTile item={it} size={40} dim={!match(it)} />{/each}</div>
          </div>
        {/if}
      {/each}
      <div class="vault" style:grid-column={inv.characters.length + 1} class:over={over === 'vault'} role="list" ondragover={(e) => allow(e, 'vault')} ondragleave={() => (over = '')} ondrop={(e) => drop(e, 'vault')}>
        <div class="chead vhead"><span class="cname">{t('d.vault')}</span><span class="cpow muted">{inv.vault_used} / {inv.vault_max}</span></div>
        {#each vaultGroups as g}
          <span class="lbl">{t(g.key)} · {g.items.length}</span>
          <div class="grid">{#each g.items as it (it.id)}<ItemTile item={it} size={44} dim={!match(it)} />{/each}</div>
        {/each}
      </div>
    </div>
  {:else}
    <div class="btabs">
      {#each charBuckets.filter((b) => b !== B.SUBCLASS) as b}
        <button class="tab" class:act={bucketTab === b} onclick={() => (bucketTab = b)}>{bucketName(b)}</button>
      {/each}
    </div>
    <div class="rows">
      {#each [...inv.characters.map((c) => ({ id: c.id, name: className(c) + ' · ◆ ' + c.light })), { id: 'vault', name: t('d.vault') }] as o}
        <div class="orow" class:over={over === 'b' + o.id} role="list" ondragover={(e) => allow(e, 'b' + o.id)} ondragleave={() => (over = '')} ondrop={(e) => drop(e, o.id)}>
          <span class="oname">{o.name}</span>
          <div class="rest">
            {#each itemsOf(o.id, bucketTab) as it (it.id)}<ItemTile item={it} size={52} dim={!match(it)} />{:else}<span class="hint">—</span>{/each}
          </div>
        </div>
      {/each}
    </div>
  {/if}
{/if}

<style>
  .top { display: flex; align-items: center; gap: 12px; padding: 14px 20px; border-bottom: 1px solid var(--line-soft); position: sticky; top: 0; background: var(--bg); z-index: 5; }
  .searchbox { flex: 1; position: relative; display: flex; align-items: center; }
  .search { width: 100%; background: var(--bg-deep); border: 1px solid #2a2f58; border-radius: 8px; padding: 9px 70px 9px 14px; font-family: var(--font-num); font-size: 14px; color: #fff; }
  .search:focus { outline: none; border-color: var(--accent); }
  .count { position: absolute; right: 34px; font-family: var(--font-num); font-size: 12px; color: var(--accent); }
  .clear { position: absolute; right: 10px; color: var(--muted); }
  .seg { display: flex; border: 1px solid #2a2f58; border-radius: 8px; overflow: hidden; }
  .seg button { padding: 7px 12px; font-size: 14px; color: var(--muted); }
  .seg button.on { background: rgba(34, 211, 238, .14); color: var(--text-strong); }
  .farm { display: flex; align-items: center; gap: 8px; font-size: 14px; color: var(--muted); }
  .busy { padding: 6px 20px; background: rgba(255, 90, 54, .12); color: var(--text-strong); font-size: 14px; }
  .cols { display: grid; grid-template-columns: repeat(var(--n), 236px) 1fr; column-gap: 14px; row-gap: 4px; padding: 14px 20px 28px; align-items: start; }
  .chead { display: flex; justify-content: space-between; align-items: center; padding: 12px; border-radius: 8px; background-color: var(--card); background-size: cover; background-position: center; border: 1px solid var(--line); min-height: 52px; }
  .cname { font-family: var(--font-head); font-weight: 700; font-size: 20px; color: #fff; text-shadow: 0 1px 3px #000; }
  .cpow { font-family: var(--font-num); font-size: 15px; color: #f5d76e; text-shadow: 0 1px 3px #000; }
  .cpow.muted { color: var(--muted); }
  .bucket { display: grid; grid-template-columns: 60px 1fr; gap: 6px; align-items: start; padding: 4px; border-radius: 8px; border: 1px dashed transparent; align-self: stretch; }
  .chead { margin-bottom: 6px; }
  .bucket.over, .vault.over, .orow.over { border-color: var(--accent); background: rgba(34, 211, 238, .05); }
  .blabel { grid-column: 1 / -1; }
  .slot { width: 56px; height: 56px; border: 1px dashed #3a4276; border-radius: 4px; }
  .rest { display: flex; flex-wrap: wrap; gap: 4px; }
  .pm { display: flex; flex-direction: column; gap: 6px; padding: 8px; border: 1px solid rgba(255, 90, 54, .4); border-radius: 8px; }
  .vault { grid-row: 1 / span var(--rows); display: flex; flex-direction: column; gap: 8px; padding: 0 4px 4px; border-radius: 8px; border: 1px dashed transparent; min-width: 0; align-self: stretch; }
  .vhead { background: var(--card); }
  .grid { display: flex; flex-wrap: wrap; gap: 4px; }
  .btabs { display: flex; gap: 4px; padding: 10px 20px 0; border-bottom: 1px solid var(--line-soft); flex-wrap: wrap; }
  .rows { display: flex; flex-direction: column; gap: 10px; padding: 14px 20px; }
  .orow { display: grid; grid-template-columns: 180px 1fr; gap: 12px; align-items: start; padding: 10px; border-radius: 10px; background: var(--card); border: 1px dashed transparent; }
  .oname { font-family: var(--font-head); font-weight: 700; font-size: 18px; color: #fff; }
</style>
