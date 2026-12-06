<script lang="ts">
  import { dapi } from '../../lib/destiny/api';
  import { dst } from '../../lib/destiny/store.svelte';
  import { tierColor, type Vendor } from '../../lib/destiny/types';
  import { t } from '../../lib/i18n/index.svelte';
  import { errText } from '../../lib/errors';

  const chars = $derived(dst.inv?.characters ?? []);
  let charId = $state('');
  let vendors = $state<Vendor[]>([]);
  let loading = $state(false);
  let error = $state('');
  let onlyMissing = $state(false);

  $effect(() => {
    if (!charId && chars.length) charId = chars[0].id;
  });
  $effect(() => {
    if (charId) load(charId);
  });

  async function load(c: string) {
    loading = true;
    error = '';
    try { vendors = await dapi.vendors(c); } catch (e) { error = String(e); }
    loading = false;
  }
  const shown = $derived(
    vendors
      .map((v) => ({ ...v, sales: onlyMissing ? v.sales.filter((s) => s.missing) : v.sales }))
      .filter((v) => v.sales.length),
  );
  function refreshIn(iso: string) {
    if (!iso) return '';
    const h = Math.round((new Date(iso).getTime() - Date.now()) / 3600000);
    return h > 0 ? t('vd.refresh', { h }) : '';
  }
</script>

<div class="page">
  <div class="row">
    <h1>{t('dp.vendors')}</h1>
    <div class="row">{#each chars as c}<button class="btn2" class:active={charId === c.id} onclick={() => (charId = c.id)}>{t('class.' + c.class_type)}</button>{/each}</div>
  </div>
  <div class="row start">
    <button class="btn2" class:active={!onlyMissing} onclick={() => (onlyMissing = false)}>{t('news.all')}</button>
    <button class="btn2" class:active={onlyMissing} onclick={() => (onlyMissing = true)}>{t('vd.missing')}</button>
    {#if loading}<span class="hint">{t('loading')}</span>{/if}
  </div>
  {#if error}<p class="warn">{errText(error)}</p>{/if}

  <div class="grid">
    {#each shown as v (v.hash)}
      <div class="card vend">
        <div class="row">
          <div class="vh">{#if v.icon}<img class="vicon" src={v.icon} alt="" />{/if}<div><div class="vname">{v.name}</div><div class="lbl">{v.subtitle}</div></div></div>
          <span class="hint small">{refreshIn(v.refresh)}</span>
        </div>
        <div class="sales">
          {#each v.sales as s}
            <div class="sale" title={`${s.name} · ${s.type_name}${s.missing ? ' · ' + t('vd.not_owned') : ''}`}>
              {#if s.icon}<img src={s.icon} alt={s.name} style:border-color={tierColor(s.tier)} class:missing={s.missing} />{:else}<span class="ph" style:border-color={tierColor(s.tier)} class:missing={s.missing}></span>{/if}
              {#if s.costs[0]}<span class="cost">{s.costs[0].quantity}</span>{/if}
            </div>
          {/each}
        </div>
      </div>
    {:else}
      {#if !loading}<p class="hint">{t('vd.none')}</p>{/if}
    {/each}
  </div>
</div>

<style>
  .page { padding: 24px 28px; display: flex; flex-direction: column; gap: 14px; }
  .start { justify-content: flex-start; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: 12px; }
  .vend { display: flex; flex-direction: column; gap: 10px; padding: 14px; }
  .vh { display: flex; gap: 10px; align-items: center; }
  .vicon { width: 36px; height: 36px; }
  .vname { font-family: var(--font-head); font-weight: 700; font-size: 19px; color: #fff; }
  .small { font-size: 12px; }
  .sales { display: flex; gap: 6px; flex-wrap: wrap; }
  .sale { display: flex; flex-direction: column; align-items: center; gap: 2px; }
  .sale img { width: 40px; height: 40px; border-radius: 4px; border: 2px solid; background: #1d2240; }
  .sale img.missing, .ph.missing { box-shadow: 0 0 0 2px var(--ok); }
  .ph { width: 40px; height: 40px; border-radius: 4px; border: 2px solid; background: #1d2240; display: block; }
  .cost { font-family: var(--font-num); font-size: 10px; color: #f5d76e; }
</style>
