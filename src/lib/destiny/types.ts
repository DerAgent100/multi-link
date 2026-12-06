export interface DCharacter { id: string; class_type: number; light: number; emblem: string; emblem_bg: string; last_played: string }
export interface DStat { hash: number; name: string; value: number }
export interface DPerk { hash: number; name: string; icon: string; desc: string; kind: number; wish: boolean }
export interface DObjective { desc: string; progress: number; total: number; complete: boolean }
export interface DItem {
  id: string; instanced: boolean; hash: number; name: string; icon: string; watermark: string;
  tier: number; item_type: number; sub_type: number; type_name: string; bucket: number;
  owner: string; equipped: boolean; postmaster: boolean; power: number; element: number;
  class_type: number; locked: boolean; masterwork: boolean; quantity: number; transferable: boolean;
  equippable: boolean; stats: DStat[]; perks: DPerk[]; wish: boolean; objectives: DObjective[]; collectible: number;
}
export interface DBucket { hash: number; name: string; order: number }
export interface DInventory {
  version: number; membership_type: number; membership_id: string; characters: DCharacter[];
  items: DItem[]; buckets: DBucket[]; vault_used: number; vault_max: number; fetched_at: number;
}
export interface TagInfo { tag: string; notes: string }
export interface LoadoutItem { id: string; hash: number; equip: boolean }
export interface Loadout { id: number; version: number; name: string; class_type: number; items: LoadoutItem[]; created: number }
export interface AuthStatus { logged_in: boolean; membership_id: string; missing: string[] }
export interface DStatus { auth: AuthStatus; manifest_d2: boolean; manifest_d1: boolean; redirect: string }
export interface OptRequest { class_type: number; mins: number[]; exotic: number | null; use_mods: boolean; exclude: string[]; limit: number }
export interface OptResult { items: string[]; stats: number[]; mods: number[]; total: number }
export interface OptOutput { results: OptResult[]; checked: number; matching: number }
export interface Bar { name: string; desc: string; icon: string; level: number; progress: number; total: number; step: string }
export interface CharProgress { character: string; milestones: Bar[]; ranks: Bar[] }
export interface Progress { season: Bar | null; characters: CharProgress[]; weekly_reset: number }
export interface Cost { name: string; icon: string; quantity: number }
export interface Sale { hash: number; name: string; icon: string; tier: number; type_name: string; costs: Cost[]; missing: boolean }
export interface Vendor { hash: number; name: string; subtitle: string; icon: string; refresh: string; sales: Sale[] }

export const TAGS = ['favorite', 'keep', 'infuse', 'junk', 'archive'] as const;
export const TAG_ICON: Record<string, string> = { favorite: '★', keep: '✓', infuse: '⇪', junk: '🗑', archive: '▣' };

/** Armor 3.0 – Reihenfolge wie im Backend */
export const ARMOR_STATS = [2996146975, 392767087, 1943323491, 1735777505, 144602215, 4244567218];

export const B = {
  KINETIC: 1498876634, ENERGY: 2465295065, POWER: 953998645,
  HELMET: 3448274439, GAUNTLETS: 3551918588, CHEST: 14239492, LEGS: 20886954, CLASS_ITEM: 1585787867,
  GHOST: 4023194814, VEHICLE: 2025709351, SHIP: 284967655, SUBCLASS: 3284755031, ENGRAMS: 375726501,
} as const;
export const WEAPON_BUCKETS = [B.KINETIC, B.ENERGY, B.POWER];
export const ARMOR_BUCKETS = [B.HELMET, B.GAUNTLETS, B.CHEST, B.LEGS, B.CLASS_ITEM];

/** Farbe nach Seltenheit (Destiny-typisch) */
export function tierColor(tier: number): string {
  return tier === 6 ? '#c8a23a' : tier === 5 ? '#6b3d8a' : tier === 4 ? '#4f7ab0' : tier === 3 ? '#3b7a4a' : '#5a5f73';
}

/** Elementfarbe: 1 Kinetik, 2 Arkus, 3 Solar, 4 Leere, 6 Stasis, 7 Strang */
export function elementColor(e: number): string {
  return ({ 2: '#7dd3fc', 3: '#f97316', 4: '#a855f7', 6: '#60a5fa', 7: '#22c55e' } as Record<number, string>)[e] ?? '';
}
