<script lang="ts">
  import { api, fmtDuration, type DayPlay } from '../api';
  import { lang } from '../i18n/index.svelte';
  import { onMount } from 'svelte';

  let days = $state<DayPlay[]>([]);
  const max = $derived(Math.max(3600, ...days.map((d) => d.seconds)));

  onMount(async () => {
    days = await api.playtimeDays(7);
  });

  function weekday(date: string) {
    return new Date(date + 'T12:00:00').toLocaleDateString(lang.code === 'en' ? 'en-GB' : 'de-DE', { weekday: 'short' });
  }
</script>

<div class="bars">
  {#each days as d}
    <div class="col" title={fmtDuration(d.seconds)}>
      <div class="bar" style:height="{Math.max(2, (d.seconds / max) * 100)}%"></div>
      <span class="lbl">{weekday(d.date)}</span>
    </div>
  {/each}
</div>

<style>
  .bars { display: flex; align-items: stretch; gap: 10px; height: 140px; }
  .col { flex: 1; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; gap: 6px; }
  .bar { width: 100%; background: var(--accent); border-radius: 6px 6px 2px 2px; opacity: .9; }
</style>
