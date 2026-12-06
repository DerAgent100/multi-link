<script lang="ts">
  /** Hotkey aufnehmen: Feld anklicken und Tastenkombination drücken. */
  import { t } from '../i18n/index.svelte';
  let { value = $bindable(''), onchange }: { value?: string; onchange?: (v: string) => void } = $props();
  let recording = $state(false);

  function keyName(e: KeyboardEvent): string | null {
    if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return null;
    if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3);
    if (/^Digit[0-9]$/.test(e.code)) return e.code.slice(5);
    if (/^F[0-9]{1,2}$/.test(e.code)) return e.code;
    const map: Record<string, string> = { Space: 'Space', Insert: 'Insert', Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown', Backquote: 'Backquote' };
    return map[e.code] ?? null;
  }

  function onkeydown(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    if (e.key === 'Escape') { recording = false; return; }
    const k = keyName(e);
    if (!k) return;
    const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift'].filter(Boolean);
    if (mods.length === 0 && !k.startsWith('F')) return; // ohne Modifier nur F-Tasten
    value = [...mods, k].join('+');
    recording = false;
    onchange?.(value);
  }
</script>

<button class="key" class:rec={recording} onclick={() => (recording = true)} {onkeydown} onblur={() => (recording = false)}>
  {recording ? t('hotkey.press') : value || '—'}
</button>

<style>
  .key { font-family: var(--font-num); font-size: 14px; color: var(--text-strong); background: var(--bg); border: 1px solid #2a2f58; border-radius: 6px; padding: 7px 12px; min-width: 170px; }
  .key:hover { border-color: var(--accent); }
  .rec { border-color: var(--action); color: var(--action); }
</style>
