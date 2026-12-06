<script lang="ts">
  let { checked = $bindable(false), label = '', onchange }: { checked?: boolean; label?: string; onchange?: (v: boolean) => void } = $props();
</script>

<button
  class="tog"
  class:on={checked}
  role="switch"
  aria-checked={checked}
  aria-label={label}
  onclick={() => { checked = !checked; onchange?.(checked); }}
></button>

<style>
  .tog { width: 42px; height: 24px; border-radius: 12px; background: #2a2f58; position: relative; flex: none; transition: background .15s; }
  .tog::after { content: ''; position: absolute; left: 3px; top: 3px; width: 18px; height: 18px; border-radius: 50%; background: var(--muted); transition: left .15s; }
  .tog.on { background: var(--accent); }
  .tog.on::after { left: 21px; background: var(--bg); }
</style>
