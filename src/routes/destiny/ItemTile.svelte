<script lang="ts">
  import type { DItem } from '../../lib/destiny/types';
  import { TAG_ICON, elementColor, tierColor } from '../../lib/destiny/types';
  import { dst, selectItem } from '../../lib/destiny/store.svelte';

  let { item, size = 48, dim = false }: { item: DItem; size?: number; dim?: boolean } = $props();
  const tag = $derived(dst.tags[item.id]?.tag);

  function dragstart(e: DragEvent) {
    e.dataTransfer?.setData('text/plain', item.id);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
  }
</script>

<button
  class="tile"
  class:dim
  class:sel={dst.selected === item.id}
  class:mw={item.masterwork}
  style:width="{size}px"
  style:height="{size}px"
  style:--tc={tierColor(item.tier)}
  draggable={item.transferable}
  ondragstart={dragstart}
  onclick={(e) => selectItem(dst.selected === item.id ? null : item.id, e)}
  title={item.name}
  aria-label={item.name}
>
  {#if item.icon}<img src={item.icon} alt="" draggable="false" />{/if}
  {#if item.watermark}<img class="wm" src={item.watermark} alt="" draggable="false" />{/if}
  {#if tag}<span class="tag">{TAG_ICON[tag]}</span>{/if}
  {#if item.wish}<span class="wish" title="God Roll">👍</span>{/if}
  {#if item.locked}<span class="lock">🔒</span>{/if}
  {#if item.power || item.quantity > 1}
    <span class="pw">
      {#if elementColor(item.element)}<i class="el" style:background={elementColor(item.element)}></i>{/if}
      {item.power || item.quantity}
    </span>
  {/if}
</button>

<style>
  .tile { position: relative; border-radius: 4px; background: var(--tc); padding: 2px; flex: none; cursor: pointer; }
  .tile.mw { box-shadow: 0 0 0 1px #f5d76e; }
  .tile img { width: 100%; height: 100%; display: block; border-radius: 2px; background: #1a1d30; }
  .tile .wm { position: absolute; inset: 2px; width: calc(100% - 4px); height: calc(100% - 4px); background: none; }
  .tile.dim { opacity: .22; }
  .tile.sel { outline: 2px solid var(--accent); outline-offset: 1px; }
  .pw { position: absolute; left: 2px; right: 2px; bottom: 2px; background: rgba(8, 10, 18, .85); font-family: var(--font-num); font-size: 10px; color: #fff; text-align: right; padding: 0 3px; display: flex; justify-content: space-between; align-items: center; gap: 2px; }
  .el { width: 6px; height: 6px; border-radius: 50%; display: inline-block; }
  .tag { position: absolute; top: 2px; right: 3px; font-size: 10px; text-shadow: 0 0 3px #000; }
  .wish { position: absolute; top: 2px; left: 3px; font-size: 10px; }
  .lock { position: absolute; top: 14px; right: 2px; font-size: 8px; }
</style>
