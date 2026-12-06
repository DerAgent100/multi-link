/** Verfügbare Overlay-Widgets und ihre Startpositionen (relativ, 0..1). */
export const WIDGETS = [
  { id: 'fps', x: 0.012, y: 0.02 },
  { id: 'clock', x: 0.88, y: 0.02 },
  { id: 'system', x: 0.012, y: 0.12 },
  { id: 'warthunder', x: 0.85, y: 0.78 },
  { id: 'vrchat', x: 0.85, y: 0.62 },
] as const;

export type WidgetId = (typeof WIDGETS)[number]['id'];
