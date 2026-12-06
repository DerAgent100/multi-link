<script lang="ts">
  import { dapi } from '../../lib/destiny/api';
  import { act, dst, findForLoadout, loadLoadouts } from '../../lib/destiny/store.svelte';
  import { B, WEAPON_BUCKETS, ARMOR_BUCKETS, ARMOR_STATS, type DItem, type Loadout } from '../../lib/destiny/types';
  import { toast } from '../../lib/stores.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { errText } from '../../lib/errors';
  import ItemTile from './ItemTile.svelte';

  const v = $derived(dst.invVersion || 2);
  const chars = $derived(dst.inv?.characters ?? []);
  let classFilter = $state<number | null>(null);
  let editing = $state<Loadout | null>(null);
  let picking = $state<number | null>(null);
  let fromChar = $state('');
  let newName = $state('');
  let fileInput: HTMLInputElement;

  const list = $derived(dst.loadouts.filter((l) => classFilter === null || l.class_type === classFilter || l.class_type === 3));
  const slots = $derived(v === 2 ? [B.SUBCLASS, ...WEAPON_BUCKETS, ...ARMOR_BUCKETS] : (dst.inv?.buckets ?? []).map((b) => b.hash));
  const bucketName = (h: number) => dst.inv?.buckets.find((b) => b.hash === h)?.name ?? '';

  function resolved(l: Loadout): (DItem | undefined)[] {
    return l.items.map((li) => findForLoadout(li.id, li.hash));
  }
  function statsOf(l: Loadout): number[] {
    const sums = [0, 0, 0, 0, 0, 0];
    for (const it of resolved(l)) {
      if (it?.item_type !== 2) continue;
      ARMOR_STATS.forEach((h, k) => (sums[k] += it.stats.find((s) => s.hash === h)?.value ?? 0));
    }
    return sums;
  }
  function defaultChar(l: Loadout) {
    return chars.find((c) => c.class_type === l.class_type)?.id ?? chars[0]?.id;
  }
  async function apply(l: Loadout, character = defaultChar(l)) {
    if (!character) return;
    const err = await act(() => dapi.applyLoadout(l.id, character));
    toast(err ? errText(err) : t('lo.applied', { name: l.name }));
  }
  async function saveFromEquipped() {
    if (!fromChar || !newName.trim()) return;
    await dapi.loadoutFromEquipped(v, fromChar, newName.trim());
    newName = '';
    await loadLoadouts(v);
    toast(t('saved'));
  }
  async function importDim(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0];
    if (!f) return;
    try {
      const r = await dapi.importDim(await f.text());
      dst.tags = await dapi.tags();
      await loadLoadouts(v);
      toast(t('lo.imported', { t: r.tags, l: r.loadouts }));
    } catch (err) {
      toast(errText(err));
    }
    (e.target as HTMLInputElement).value = '';
  }

  // Editor
  function edit(l: Loadout | null) {
    editing = l ? structuredClone($state.snapshot(l)) as Loadout : { id: 0, version: v, name: '', class_type: chars[0]?.class_type ?? 0, items: [], created: 0 };
    picking = null;
  }
  function slotItem(bucket: number) {
    if (!editing) return undefined;
    for (const li of editing.items) {
      const it = findForLoadout(li.id, li.hash);
      if (it?.bucket === bucket) return { li, it };
    }
    return undefined;
  }
  const candidates = $derived(
    picking === null || !editing
      ? []
      : (dst.inv?.items ?? [])
          .filter((i) => i.bucket === picking && (i.class_type === 3 || i.class_type === editing!.class_type))
          .sort((a, b) => b.tier - a.tier || b.power - a.power),
  );
  function pick(it: DItem) {
    if (!editing || picking === null) return;
    editing.items = editing.items.filter((li) => findForLoadout(li.id, li.hash)?.bucket !== picking);
    editing.items.push({ id: it.id, hash: it.hash, equip: true });
    picking = null;
  }
  function removeSlot(bucket: number) {
    if (editing) editing.items = editing.items.filter((li) => findForLoadout(li.id, li.hash)?.bucket !== bucket);
  }
  async function saveEdit() {
    if (!editing) return;
    try {
      await dapi.saveLoadout(editing);
      editing = null;
      await loadLoadouts(v);
      toast(t('saved'));
    } catch (e) {
      toast(errText(e));
    }
  }
  async function del(l: Loadout) {
    await dapi.deleteLoadout(l.id);
    editing = null;
    await loadLoadouts(v);
  }
  const STAT_SHORT = ['lo.s0', 'lo.s1', 'lo.s2', 'lo.s3', 'lo.s4', 'lo.s5'];
</script>

<div class="page">
  <div class="row">
    <h1>{t('dp.loadouts')}</h1>
    <div class="row">
      <input type="file" accept=".json,application/json" bind:this={fileInput} onchange={importDim} hidden />
      <button class="btn2" onclick={() => fileInput.click()}>{t('lo.import')}</button>
      <button class="btn2" onclick={() => edit(null)}>+ {t('lo.new')}</button>
    </div>
  </div>

  <div class="row wrap">
    <div class="row">
      <button class="btn2" class:active={classFilter === null} onclick={() => (classFilter = null)}>{t('news.all')}</button>
      {#each [0, 1, 2] as c}<button class="btn2" class:active={classFilter === c} onclick={() => (classFilter = c)}>{t('class.' + c)}</button>{/each}
    </div>
    <div class="row">
      <select class="inp short" bind:value={fromChar}>
        <option value="">{t('lo.from_char')}</option>
        {#each chars as c}<option value={c.id}>{t('class.' + c.class_type)} · ◆ {c.light}</option>{/each}
      </select>
      <input class="inp" placeholder={t('lo.name_ph')} bind:value={newName} />
      <button class="btn2" disabled={!fromChar || !newName.trim()} onclick={saveFromEquipped}>{t('lo.save_equipped')}</button>
    </div>
  </div>

  {#if editing}
    <div class="card editor">
      <div class="row">
        <input class="inp title" placeholder={t('lo.name_ph')} bind:value={editing.name} />
        <select class="inp short" bind:value={editing.class_type}>
          {#each [0, 1, 2, 3] as c}<option value={c}>{t('class.' + c)}</option>{/each}
        </select>
        <div class="row">
          {#if editing.id}<button class="btn2" onclick={() => del(editing!)}>{t('delete')}</button>{/if}
          <button class="btn2" onclick={() => (editing = null)}>{t('cancel')}</button>
          <button class="btn" onclick={saveEdit} disabled={!editing.name.trim()}>{t('save')}</button>
        </div>
      </div>
      <div class="slots">
        {#each slots as b}
          {@const si = slotItem(b)}
          <span class="lbl">{bucketName(b)}</span>
          <div class="slotrow">
            {#if si}
              <ItemTile item={si.it} size={46} />
              <span class="nm">{si.it.name}</span>
              <label class="eqchk"><input type="checkbox" bind:checked={si.li.equip} /> {t('lo.equip')}</label>
              <button class="btn2 small" onclick={() => (picking = b)}>{t('lo.change')}</button>
              <button class="btn2 small" onclick={() => removeSlot(b)}>✕</button>
            {:else}
              <button class="drop" onclick={() => (picking = b)}>+</button><span class="hint">{t('lo.pick_hint')}</span>
            {/if}
          </div>
          {#if picking === b}
            <div class="picker">
              {#each candidates as c (c.id)}<button class="pick" onclick={() => pick(c)} title={c.name}><ItemTile item={c} size={44} /></button>{:else}<span class="hint">{t('lo.none')}</span>{/each}
            </div>
          {/if}
        {/each}
      </div>
    </div>
  {/if}

  <div class="grid">
    {#each list as l (l.id)}
      {@const st = statsOf(l)}
      <div class="card lcard">
        <div class="row">
          <div><h3>{l.name}</h3><span class="hint">{t('class.' + l.class_type)} · {l.items.length} Items</span></div>
          <div class="row">
            <button class="btn2" onclick={() => edit(l)}>{t('lo.edit')}</button>
            <button class="btn" disabled={!!dst.busy} onclick={() => apply(l)}>{t('lo.apply')}</button>
          </div>
        </div>
        <div class="items">
          {#each resolved(l) as it}{#if it}<ItemTile item={it} size={46} />{:else}<div class="missing" title={t('lo.missing')}>?</div>{/if}{/each}
        </div>
        {#if v === 2 && st.some((x) => x > 0)}
          <div class="stats">{#each st as x, k}<span>{t(STAT_SHORT[k])} <b>{x}</b></span>{/each}</div>
        {/if}
        {#if chars.length > 1}
          <div class="row start">
            <span class="hint">{t('lo.apply_on')}</span>
            {#each chars.filter((c) => l.class_type === 3 || c.class_type === l.class_type) as c}
              <button class="btn2 small" disabled={!!dst.busy} onclick={() => apply(l, c.id)}>{t('class.' + c.class_type)}</button>
            {/each}
          </div>
        {/if}
      </div>
    {:else}
      <p class="hint">{t('lo.empty')}</p>
    {/each}
  </div>
</div>

<style>
  .page { padding: 24px 28px; display: flex; flex-direction: column; gap: 16px; }
  .wrap { flex-wrap: wrap; }
  .start { justify-content: flex-start; }
  .short { min-width: 150px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(460px, 1fr)); gap: 14px; }
  .lcard { display: flex; flex-direction: column; gap: 12px; }
  .lcard h3 { margin: 0; }
  .items { display: flex; gap: 5px; flex-wrap: wrap; }
  .missing { width: 46px; height: 46px; border: 1px dashed #3a4276; border-radius: 4px; display: grid; place-items: center; color: var(--muted); }
  .stats { display: flex; gap: 12px; font-family: var(--font-num); font-size: 13px; color: #c8cce8; flex-wrap: wrap; }
  .stats b { color: #fff; }
  .editor { border-color: var(--accent); display: flex; flex-direction: column; gap: 14px; }
  .title { flex: 1; font-family: var(--font); font-size: 18px; }
  .slots { display: grid; grid-template-columns: 130px 1fr; gap: 10px 14px; align-items: center; }
  .slotrow { display: flex; align-items: center; gap: 10px; }
  .slotrow .nm { color: #fff; }
  .eqchk { display: flex; gap: 4px; align-items: center; font-size: 14px; color: var(--muted); }
  .drop { width: 46px; height: 46px; border: 1px dashed #3a4276; border-radius: 4px; color: #6f76a8; font-size: 20px; }
  .drop:hover { border-color: var(--accent); color: var(--accent); }
  .picker { grid-column: 1 / -1; display: flex; flex-wrap: wrap; gap: 4px; padding: 10px; background: var(--bg-deep); border-radius: 8px; max-height: 220px; overflow-y: auto; }
  .pick { padding: 0; }
  .small { font-size: 13px; padding: 4px 9px; }
</style>
