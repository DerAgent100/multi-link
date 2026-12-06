<script lang="ts">
  import { onMount } from 'svelte';
  import { dapi } from '../../lib/destiny/api';
  import { dst } from '../../lib/destiny/store.svelte';
  import type { Progress, Vendor } from '../../lib/destiny/types';
  import { t } from '../../lib/i18n/index.svelte';
  import { errText } from '../../lib/errors';
  import ItemTile from './ItemTile.svelte';

  let prog = $state<Progress | null>(null);
  let vendors = $state<Vendor[]>([]);
  let error = $state('');
  let now = $state(Date.now());
  const chars = $derived(dst.inv?.characters ?? []);
  let charId = $state('');
  $effect(() => { if (!charId && chars.length) charId = chars[0].id; });

  const cp = $derived(prog?.characters.find((c) => c.character === charId));
  const bounties = $derived((dst.inv?.items ?? []).filter((i) => i.owner === charId && i.item_type === 26));
  const quests = $derived((dst.inv?.items ?? []).filter((i) => i.owner === charId && i.item_type === 12).slice(0, 8));

  onMount(() => {
    load();
    const id = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(id);
  });
  async function load() {
    try {
      prog = await dapi.progress();
      if (charId) vendors = (await dapi.vendors(charId)).slice(0, 4);
    } catch (e) {
      error = String(e);
    }
  }

  function countdown(ts: number) {
    const d = Math.max(0, ts - now / 1000);
    return `${Math.floor(d / 86400)} T ${Math.floor((d % 86400) / 3600)} Std ${Math.floor((d % 3600) / 60)} Min`;
  }
  const pct = (p: number, tot: number) => Math.min(100, (p / Math.max(1, tot)) * 100);
  const objPct = (i: { objectives: { progress: number; total: number }[] }) =>
    i.objectives.length ? (i.objectives.reduce((a, o) => a + Math.min(o.progress, o.total) / o.total, 0) / i.objectives.length) * 100 : 0;
</script>

<div class="page">
  <div class="row">
    <h1>{t('dp.progress')}</h1>
    <div class="row">{#each chars as c}<button class="btn2" class:active={charId === c.id} onclick={() => (charId = c.id)}>{t('class.' + c.class_type)}</button>{/each}</div>
  </div>
  {#if error}<p class="warn">{errText(error)}</p>{/if}

  <div class="card season">
    <div><div class="lbl">{t('pr.season')}</div><div class="rank">{prog?.season?.level ?? '–'}</div></div>
    <div class="grow">
      <div class="row"><span class="strong">{prog?.season?.name ?? ''}</span><span class="num small">{prog?.season ? `${prog.season.progress.toLocaleString()} / ${prog.season.total.toLocaleString()} XP` : ''}</span></div>
      <div class="bar big"><div style:width="{prog?.season ? pct(prog.season.progress, prog.season.total) : 0}%"></div></div>
    </div>
    <div class="right"><div class="lbl">{t('pr.reset')}</div><div class="num small">{prog ? countdown(prog.weekly_reset) : '–'}</div></div>
  </div>

  <div class="g3">
    <div class="card">
      <h3>{t('pr.milestones')}</h3>
      {#each cp?.milestones ?? [] as m}
        <div class="prog" title={m.desc}>
          <div class="row"><span class="t">{m.name}</span><span class="num small">{Math.round(pct(m.progress, m.total))}%</span></div>
          <div class="bar"><div class:done={m.progress >= m.total} style:width="{pct(m.progress, m.total)}%"></div></div>
        </div>
      {:else}<p class="hint">{prog ? t('pr.none') : t('loading')}</p>{/each}
    </div>
    <div class="card">
      <h3>{t('pr.bounties')} ({bounties.length}/63)</h3>
      {#each bounties as b (b.id)}
        <div class="bounty"><ItemTile item={b} size={38} /><div class="grow"><span class="t">{b.name}</span><div class="bar"><div class:done={objPct(b) >= 100} style:width="{objPct(b)}%"></div></div></div></div>
      {:else}<p class="hint">{t('pr.no_bounties')}</p>{/each}
    </div>
    <div class="card">
      <h3>{t('pr.quests')}</h3>
      {#each quests as q (q.id)}
        <div class="bounty"><ItemTile item={q} size={38} /><div class="grow"><span class="t">{q.name}</span><div class="bar"><div style:width="{objPct(q)}%"></div></div></div></div>
      {:else}<p class="hint">{t('pr.no_quests')}</p>{/each}
      <h3 class="mt">{t('pr.ranks')}</h3>
      {#each (cp?.ranks ?? []).slice(0, 6) as r}
        <div class="prog">
          <div class="row"><span class="t">{r.name} · {r.step || t('pr.rank') + ' ' + r.level}</span><span class="num small">{Math.round(pct(r.progress, r.total))}%</span></div>
          <div class="bar"><div style:width="{pct(r.progress, r.total)}%"></div></div>
        </div>
      {/each}
    </div>
  </div>

  {#if vendors.length}
    <div class="row"><h3 class="nomb">{t('pr.vendors_today')}</h3><button class="btn2" onclick={() => (dst.page = 'vendors')}>{t('pr.all_vendors')} →</button></div>
    <div class="vendors">
      {#each vendors as v}
        <div class="card vend">
          <div class="row"><span class="vname">{v.name}</span><span class="lbl">{v.subtitle}</span></div>
          <div class="vitems">{#each v.sales.slice(0, 7) as s}{#if s.icon}<img src={s.icon} alt={s.name} title={s.name} class:missing={s.missing} />{:else}<span class="ph" title={s.name} class:missing={s.missing}></span>{/if}{/each}</div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .page { padding: 24px 28px; display: flex; flex-direction: column; gap: 14px; }
  .season { display: grid; grid-template-columns: auto 1fr auto; gap: 18px; align-items: center; }
  .rank { font-family: var(--font-head); font-weight: 700; font-size: 44px; color: #fff; line-height: 1; }
  .grow { flex: 1; display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .right { text-align: right; }
  .strong { color: #fff; }
  .small { font-size: 13px; }
  .g3 { display: grid; grid-template-columns: repeat(3, 1fr); gap: 14px; align-items: start; }
  .prog { display: flex; flex-direction: column; gap: 4px; padding: 7px 0; border-bottom: 1px solid var(--line-soft); }
  .prog:last-child { border-bottom: 0; }
  .t { color: #fff; font-size: 14px; }
  .bar { height: 6px; background: var(--line-soft); border-radius: 3px; overflow: hidden; }
  .bar.big { height: 10px; }
  .bar div { height: 100%; background: var(--accent); }
  .bar div.done { background: var(--ok); }
  .bounty { display: flex; gap: 10px; align-items: center; padding: 5px 0; }
  .mt { margin-top: 14px; }
  .nomb { margin: 0; }
  .vendors { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; }
  .vend { display: flex; flex-direction: column; gap: 8px; padding: 12px; }
  .vname { font-family: var(--font-head); font-weight: 700; font-size: 18px; color: #fff; }
  .vitems { display: flex; gap: 5px; flex-wrap: wrap; }
  .vitems img { width: 36px; height: 36px; border-radius: 4px; background: #1d2240; }
  .vitems img.missing, .ph.missing { outline: 2px solid var(--ok); }
  .ph { width: 36px; height: 36px; border-radius: 4px; background: #1d2240; display: block; }
</style>
