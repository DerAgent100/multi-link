<script lang="ts">
  import { dapi } from '../../lib/destiny/api';
  import { act, dst, itemById, moveItem, selectItem, setTag } from '../../lib/destiny/store.svelte';
  import { TAGS, TAG_ICON, ARMOR_STATS, tierColor } from '../../lib/destiny/types';
  import { toast } from '../../lib/stores.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { errText } from '../../lib/errors';

  const item = $derived(dst.selected ? itemById(dst.selected) : undefined);
  const chars = $derived(dst.inv?.characters ?? []);
  const info = $derived(item ? dst.tags[item.id] ?? { tag: '', notes: '' } : { tag: '', notes: '' });
  let notes = $state('');
  $effect(() => { notes = info.notes; });

  // Position neben dem Klickpunkt – mit gemessener Größe komplett im Fenster gehalten
  const M = 8;
  let w = $state(360);
  let h = $state(0);
  let vw = $state(window.innerWidth);
  let vh = $state(window.innerHeight);
  // Rechts vom Klickpunkt; passt es nicht, links davon
  const left = $derived.by(() => {
    const right = dst.anchor.x + 16;
    const x = right + w + M <= vw ? right : dst.anchor.x - w - 16;
    return Math.max(M, Math.min(x, vw - w - M));
  });
  const top = $derived(Math.max(M, Math.min(dst.anchor.y - 40, vh - h - M)));

  const isArmor = $derived(item?.item_type === 2);
  const armorTotal = $derived(item ? item.stats.filter((s) => ARMOR_STATS.includes(s.hash)).reduce((a, s) => a + s.value, 0) : 0);
  const perks = $derived(item?.perks.filter((p) => p.kind !== 1) ?? []);
  const mods = $derived(item?.perks.filter((p) => p.kind === 1) ?? []);

  async function run(target: string, equip: boolean) {
    if (!item) return;
    const err = await moveItem(item, target, equip);
    if (err) toast(errText(err));
  }
  async function toggleLock() {
    if (!item) return;
    const err = await act(() => dapi.lock(item.id, !item.locked));
    if (err) toast(errText(err));
  }
  async function tag(tg: string) {
    if (item) await setTag(item.id, { tag: info.tag === tg ? '' : tg, notes: info.notes });
  }
  async function saveNotes() {
    if (item && notes !== info.notes) await setTag(item.id, { tag: info.tag, notes });
  }
  function canEquip(classType: number) {
    return item && item.equippable && (item.class_type === 3 || item.class_type === classType);
  }
</script>

<svelte:window bind:innerWidth={vw} bind:innerHeight={vh} onkeydown={(e) => e.key === 'Escape' && selectItem(null)} />

{#if item}
  <div class="pop" bind:offsetWidth={w} bind:offsetHeight={h} style:left="{left}px" style:top="{top}px" role="dialog" aria-label={item.name}>
    <div class="head" style:--tc={tierColor(item.tier)}>
      <div class="row">
        <div>
          <div class="name">{item.name}</div>
          <div class="type">{item.type_name}{item.equipped ? ' · ' + t('d.equipped') : ''}</div>
        </div>
        <button class="x" onclick={() => selectItem(null)} aria-label={t('close')}>✕</button>
      </div>
      {#if item.power}<div class="pow">◆ {item.power}</div>{/if}
    </div>

    {#if perks.length}
      <div>
        <div class="lbl">{t('d.perks')}{#if item.wish}<span class="ok"> · 👍 {t('d.godroll')}</span>{/if}</div>
        <div class="perks">
          {#each perks as p}
            <div class="perk" class:wish={p.wish} title={p.desc}>
              {#if p.icon}<img src={p.icon} alt="" />{:else}<i></i>{/if}<span>{p.name}</span>
            </div>
          {/each}
        </div>
      </div>
    {/if}
    {#if mods.length}
      <div class="mods"><span class="lbl">{t('d.mods')}</span>{#each mods as m}<img src={m.icon} alt={m.name} title={m.name + ' – ' + m.desc} />{/each}</div>
    {/if}

    {#if item.stats.length}
      <div>
        <div class="lbl">{t('d.stats')}{#if isArmor} · {t('d.total')} <span class="num">{armorTotal}</span>{/if}</div>
        {#each item.stats.slice(0, 9) as s}
          <div class="stat">
            <span>{s.name}</span>
            <div class="bar"><div style:width="{Math.min(100, isArmor ? (s.value / 45) * 100 : s.value)}%" class:mw={item.masterwork}></div></div>
            <span class="num">{s.value}</span>
          </div>
        {/each}
      </div>
    {/if}

    {#each item.objectives as o}
      <div class="obj"><span>{o.desc || t('d.objective')}</span><span class="num">{o.progress}/{o.total}</span></div>
      <div class="bar"><div style:width="{Math.min(100, (o.progress / o.total) * 100)}%" class:done={o.complete}></div></div>
    {/each}

    <div class="tags">
      {#each TAGS as tg}
        <button class:on={info.tag === tg} onclick={() => tag(tg)}>{TAG_ICON[tg]} {t('tag.' + tg)}</button>
      {/each}
    </div>
    <textarea class="notes" rows="2" placeholder={t('d.notes_ph')} bind:value={notes} onblur={saveNotes}></textarea>

    <div class="acts">
      {#each chars as c}
        {#if canEquip(c.class_type) && !(item.owner === c.id && item.equipped)}
          <button class="btn" disabled={!!dst.busy} onclick={() => run(c.id, true)}>{t('d.equip_on', { c: t('class.' + c.class_type) })}</button>
        {/if}
      {/each}
      {#each chars as c}
        {#if item.owner !== c.id && item.transferable}
          <button class="btn2" disabled={!!dst.busy} onclick={() => run(c.id, false)}>→ {t('class.' + c.class_type)}</button>
        {/if}
      {/each}
      {#if item.owner !== 'vault' && item.transferable && !item.postmaster}
        <button class="btn2" disabled={!!dst.busy} onclick={() => run('vault', false)}>→ {t('d.vault')}</button>
      {/if}
      {#if item.postmaster}
        <button class="btn2" disabled={!!dst.busy} onclick={() => run(item.owner, false)}>{t('d.pull')}</button>
      {/if}
      {#if item.instanced && dst.invVersion !== 1 && (item.item_type === 2 || item.item_type === 3)}
        <button class="btn2" onclick={toggleLock}>{item.locked ? '🔓 ' + t('d.unlock') : '🔒 ' + t('d.lock')}</button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .pop { position: fixed; width: min(360px, calc(100vw - 16px)); max-height: calc(100vh - 16px); overflow-y: auto; z-index: 60; background: #0e1120; border: 1px solid #3b4785; border-radius: 12px; padding: 14px; display: flex; flex-direction: column; gap: 12px; box-shadow: 0 18px 50px rgba(0, 0, 0, .55); }
  .head { border-radius: 10px; padding: 12px 14px; background: linear-gradient(180deg, color-mix(in srgb, var(--tc) 70%, #000), color-mix(in srgb, var(--tc) 35%, #000)); }
  .name { font-family: var(--font-head); font-weight: 700; font-size: 22px; color: #fff; line-height: 1.05; }
  .type { font-size: 13px; color: #e8dcf5; margin-top: 3px; }
  .pow { font-family: var(--font-num); font-size: 24px; color: #fff; font-weight: 600; margin-top: 6px; }
  .x { color: #fff; font-size: 16px; align-self: flex-start; }
  .perks { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; margin-top: 6px; }
  .perk { display: flex; flex-direction: column; align-items: center; gap: 4px; font-size: 11px; text-align: center; color: #c8cce8; }
  .perk img, .perk i { width: 36px; height: 36px; border-radius: 50%; background: #1d2240; border: 1px solid #3a4276; display: block; }
  .perk.wish img, .perk.wish i { border-color: var(--ok); box-shadow: 0 0 0 2px rgba(34, 197, 94, .3); }
  .mods { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .mods img { width: 28px; height: 28px; border-radius: 4px; background: #1d2240; }
  .stat { display: grid; grid-template-columns: 110px 1fr 36px; gap: 8px; align-items: center; font-size: 14px; padding: 2px 0; }
  .stat .num { text-align: right; font-size: 13px; }
  .bar { height: 7px; background: var(--line-soft); border-radius: 3px; overflow: hidden; }
  .bar div { height: 100%; background: #d8dcf0; }
  .bar div.mw { background: #f5d76e; }
  .bar div.done { background: var(--ok); }
  .obj { display: flex; justify-content: space-between; font-size: 14px; }
  .tags { display: flex; gap: 6px; flex-wrap: wrap; }
  .tags button { border: 1px solid #333a66; border-radius: 6px; padding: 4px 9px; font-size: 13px; }
  .tags button.on { border-color: var(--accent); color: #fff; background: rgba(34, 211, 238, .08); }
  .notes { background: var(--bg-deep); border: 1px solid #2a2f58; border-radius: 8px; padding: 8px 10px; font-size: 14px; color: #fff; font-family: var(--font); resize: vertical; }
  .notes:focus { outline: none; border-color: var(--accent); }
  .acts { display: flex; gap: 6px; flex-wrap: wrap; }
  .acts .btn { font-size: 13px; padding: 8px 12px; }
  .acts .btn2 { font-size: 14px; padding: 6px 10px; }
</style>
