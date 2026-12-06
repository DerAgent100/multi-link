<script lang="ts">
  /** Einfaches Liniendiagramm. series: [{values, color, label}] */
  let {
    series,
    labels = [],
    height = 160,
  }: { series: { values: number[]; color: string; label: string; dashed?: boolean }[]; labels?: string[]; height?: number } = $props();

  const W = 600;
  const pad = 8;
  const all = $derived(series.flatMap((s) => s.values));
  const min = $derived(all.length ? Math.min(...all) : 0);
  const max = $derived(all.length ? Math.max(...all) : 1);

  function points(values: number[]): string {
    if (values.length === 0) return '';
    const span = max - min || 1;
    const step = values.length > 1 ? W / (values.length - 1) : 0;
    return values
      .map((v, i) => `${(i * step).toFixed(1)},${(pad + (1 - (v - min) / span) * (height - pad * 2)).toFixed(1)}`)
      .join(' ');
  }
</script>

<svg viewBox="0 0 {W} {height + 18}" preserveAspectRatio="none" role="img" aria-label={series.map((s) => s.label).join(', ')}>
  <line x1="0" y1={height} x2={W} y2={height} stroke="var(--line)" />
  {#each series as s}
    {#if s.values.length === 1}
      <circle cx={W / 2} cy={height / 2} r="5" fill={s.color} />
    {:else}
      <polyline fill="none" stroke={s.color} stroke-width="2.5" stroke-dasharray={s.dashed ? '6 5' : ''} points={points(s.values)} vector-effect="non-scaling-stroke" />
    {/if}
  {/each}
  {#if labels.length}
    <text x="0" y={height + 15}>{labels[0]}</text>
    <text x={W} y={height + 15} text-anchor="end">{labels[labels.length - 1]}</text>
  {/if}
</svg>
{#if series.length > 1}
  <div class="legend">
    {#each series as s}<span style:color={s.color}>{s.dashed ? '- -' : '—'} {s.label}</span>{/each}
  </div>
{/if}

<style>
  svg { width: 100%; height: auto; display: block; }
  text { font-family: var(--font-num); font-size: 12px; fill: var(--muted); }
  .legend { display: flex; gap: 16px; font-size: 13px; letter-spacing: .06em; text-transform: uppercase; font-weight: 600; margin-top: 6px; }
</style>
