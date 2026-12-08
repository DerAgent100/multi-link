import { listen } from '@tauri-apps/api/event';
import { mcapi, type Crash, type DepReport, type Overview, type Progress } from './api';

export type McPage = 'instances' | 'discover' | 'servers' | 'tools' | 'settings';

export const mc = $state({
  page: 'instances' as McPage,
  ov: null as Overview | null,
  selected: '' as string,
  /** Fortschritt pro Instanz (Installation/Start) */
  progress: {} as Record<string, Progress>,
  /** Letzter Absturz pro Instanz */
  crashes: {} as Record<string, Crash | null>,
  /** Zuletzt automatisch nachgeladene Mods je Instanz/Server */
  deps: {} as Record<string, { report: DepReport; after_crash: boolean } | null>,
  flyoutOpen: false,
  error: '',
  /** Ziel für „Entdecken“: instance:<id> oder server:<id> */
  target: '' as string,
  /** Vorauswahl für „Entdecken“ */
  discoverKind: 'mods' as 'mods' | 'modpacks' | 'resourcepacks' | 'shaderpacks',
  selectedServer: '' as string,
});

/** „Entdecken“ für ein Ziel öffnen */
export function discoverFor(target: string, kind: 'mods' | 'modpacks' | 'resourcepacks' | 'shaderpacks' = 'mods') {
  mc.target = target;
  mc.discoverKind = kind;
  mc.page = 'discover';
}

let listening = false;

export async function loadOverview() {
  mc.ov = await mcapi.overview();
  if (!mc.selected || !mc.ov.instances.some((i) => i.id === mc.selected)) {
    mc.selected = mc.ov.instances[0]?.id ?? '';
  }
  return mc.ov;
}

export async function initMinecraft() {
  await loadOverview();
  if (listening) return;
  listening = true;
  await listen<Progress>('mc-progress', (e) => {
    mc.progress[e.payload.id] = e.payload;
    if (e.payload.stage === 'ready' || e.payload.stage === 'done') loadOverview();
  });
  await listen<{ id: string }>('mc-started', (e) => {
    delete mc.progress[e.payload.id];
    mc.deps[e.payload.id] = null;
    mc.crashes[e.payload.id] = null;
    loadOverview();
  });
  await listen<{ id: string; code: number; crash: Crash | null }>('mc-exit', (e) => {
    mc.crashes[e.payload.id] = e.payload.crash;
    loadOverview();
  });
  await listen<{ id: string; report: DepReport; after_crash: boolean }>('mc-deps', (e) => {
    mc.deps[e.payload.id] = { report: e.payload.report, after_crash: e.payload.after_crash };
  });
  await listen('settings-changed', () => loadOverview());
}

export function selectedInstance() {
  return mc.ov?.instances.find((i) => i.id === mc.selected) ?? null;
}

/** Fortschritt als Text, z. B. "Assets 1200/3400" */
export function progressText(p: Progress | undefined, tr: (k: string) => string): string {
  if (!p) return '';
  if (p.stage === 'error') return p.message;
  const label = tr('mc.stage_' + p.stage);
  return p.total > 1 ? `${label} ${p.done}/${p.total}` : p.message ? `${label} · ${p.message}` : label;
}

export function busy(id: string) {
  const p = mc.progress[id];
  return !!p && !['ready', 'done', 'error', 'waiting_launcher'].includes(p.stage);
}

export function fmtHours(secs: number) {
  const h = secs / 3600;
  return h < 1 ? `${Math.round(secs / 60)} min` : `${h.toFixed(h < 10 ? 1 : 0)} h`;
}

export function fmtSize(bytes: number) {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
