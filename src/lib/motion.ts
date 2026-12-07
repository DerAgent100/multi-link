import { cubicOut } from 'svelte/easing';
import type { TransitionConfig } from 'svelte/transition';

/** Nutzer hat in Windows „Animationen anzeigen“ ausgeschaltet → keine Bewegung. */
const reduced = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

/** Einblenden beim Wechsel einer Kategorie: leicht von unten hereingleiten und aufblenden. */
export function slideIn(_node: Element, { y = 12, duration = 240 }: { y?: number; duration?: number } = {}): TransitionConfig {
  if (reduced()) return { duration: 0 };
  return {
    duration,
    easing: cubicOut,
    css: (t, u) => `opacity:${t};transform:translateY(${u * y}px)`,
  };
}
