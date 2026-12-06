import { listen } from '@tauri-apps/api/event';
import { dapi } from './api';
import type { DInventory, DItem, DStatus, Loadout, TagInfo } from './types';
import { dupeMap, parseSearch } from './search';

export type DPage = 'overview' | 'inventory' | 'loadouts' | 'optimizer' | 'progress' | 'vendors';

export const dst = $state({
  page: 'overview' as DPage,
  status: null as DStatus | null,
  inv: null as DInventory | null,
  invVersion: 0,
  tags: {} as Record<string, TagInfo>,
  loadouts: [] as Loadout[],
  loading: false,
  busy: 0,
  error: '',
  query: '',
  selected: null as string | null,
  anchor: { x: 0, y: 0 },
  manifest: '' as string,
  flyoutOpen: false,
});

let listening = false;

export function version(game: string | null): number {
  return game === 'destiny1' ? 1 : 2;
}

export async function loadStatus() {
  dst.status = await dapi.status();
  return dst.status;
}

export async function loadInventory(v: number, force = false) {
  if (!dst.status?.auth.logged_in) return;
  dst.loading = true;
  dst.error = '';
  try {
    dst.inv = await dapi.inventory(v, force);
    dst.invVersion = v;
    dst.tags = await dapi.tags();
  } catch (e) {
    dst.error = String(e);
    if (String(e) === 'NOT_LOGGED_IN') await loadStatus();
  }
  dst.loading = false;
}

export async function loadLoadouts(v: number) {
  dst.loadouts = await dapi.loadouts(v);
}

export async function initDestiny(v: number) {
  await loadStatus();
  if (!listening) {
    listening = true;
    listen('destiny-auth', async () => {
      await loadStatus();
      await loadInventory(dst.invVersion || 2, true);
    });
    listen<{ version: number }>('destiny-inventory', async (e) => {
      // Hintergrund-Aktualisierung: Zwischenspeicher abholen
      if (e.payload.version === (dst.invVersion || 2) && !dst.busy) {
        dst.inv = await dapi.inventory(e.payload.version, false);
      }
    });
    listen<{ state: string }>('destiny-manifest', (e) => (dst.manifest = e.payload.state === 'ready' ? '' : e.payload.state));
    listen<{ steps: number }>('destiny-busy', (e) => (dst.busy = e.payload.steps));
  }
  if (!dst.inv || dst.invVersion !== v) await loadInventory(v);
  await loadLoadouts(v);
}

/** Aktion ausführen und Inventar übernehmen; Fehlertext zurückgeben */
export async function act(fn: () => Promise<DInventory>): Promise<string> {
  try {
    dst.inv = await fn();
    return '';
  } catch (e) {
    return String(e);
  }
}

export function moveItem(item: DItem, target: string, equip = false) {
  return act(() => dapi.move(dst.invVersion || 2, item.id, target, equip));
}

export async function setTag(id: string, info: TagInfo) {
  await dapi.setTag(id, info);
  if (!info.tag && !info.notes) delete dst.tags[id];
  else dst.tags[id] = info;
}

export function matcher() {
  const pred = parseSearch(dst.query);
  const ctx = { tags: dst.tags, dupes: dupeMap(dst.inv?.items ?? []) };
  return (i: DItem) => pred(i, ctx);
}

export function selectItem(id: string | null, e?: MouseEvent) {
  dst.selected = id;
  if (e) dst.anchor = { x: e.clientX, y: e.clientY };
}

export function itemById(id: string): DItem | undefined {
  return dst.inv?.items.find((i) => i.id === id);
}

export function findForLoadout(id: string, hash: number): DItem | undefined {
  return itemById(id) ?? dst.inv?.items.find((i) => i.hash === hash);
}
