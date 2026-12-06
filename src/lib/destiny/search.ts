/**
 * Suchsprache für das Inventar (angelehnt an DIM):
 *   is:weapon  is:armor  is:exotic  is:legendary  is:dupe  is:equipped  is:locked  is:unlocked
 *   is:wishlist (God Roll)  is:masterwork  is:postmaster  is:vault
 *   is:kinetic  is:energy  is:power   is:arc  is:solar  is:void  is:stasis  is:strand
 *   tag:favorite|keep|infuse|junk|archive|none   notes:text
 *   power:>2000  power:<=1990  power:2010
 *   class:titan|hunter|warlock
 *   stat:health:>100  (Armor 3.0: weapons, health, class, grenade, super, melee)   total:>300
 *   freier Text = Name oder Typ;  "-" davor = Verneinung;  "mehrere wörter" in Anführungszeichen
 */
import type { DItem, TagInfo } from './types';
import { ARMOR_STATS, B, WEAPON_BUCKETS } from './types';

export interface SearchCtx {
  tags: Record<string, TagInfo>;
  dupes: Map<number, number>;
}

type Pred = (i: DItem, c: SearchCtx) => boolean;

const STAT_KEYS: Record<string, number> = {
  weapons: ARMOR_STATS[0], waffen: ARMOR_STATS[0],
  health: ARMOR_STATS[1], gesundheit: ARMOR_STATS[1],
  class: ARMOR_STATS[2], klasse: ARMOR_STATS[2],
  grenade: ARMOR_STATS[3], granate: ARMOR_STATS[3],
  super: ARMOR_STATS[4],
  melee: ARMOR_STATS[5], nahkampf: ARMOR_STATS[5],
};

const ELEMENTS: Record<string, number> = { kinetic: 1, arc: 2, solar: 3, void: 4, stasis: 6, strand: 7 };
const CLASSES: Record<string, number> = { titan: 0, hunter: 1, jäger: 1, jaeger: 1, warlock: 2 };

export function compare(value: number, expr: string): boolean {
  const m = expr.match(/^(>=|<=|>|<|=)?\s*(\d+)$/);
  if (!m) return false;
  const n = Number(m[2]);
  switch (m[1]) {
    case '>': return value > n;
    case '<': return value < n;
    case '>=': return value >= n;
    case '<=': return value <= n;
    default: return value === n;
  }
}

function tokenize(q: string): string[] {
  const out: string[] = [];
  const re = /(-?)(?:"([^"]*)"|(\S+))/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(q))) out.push(m[1] + (m[2] ?? m[3]));
  return out;
}

const statTotal = (i: DItem) => i.stats.filter((s) => ARMOR_STATS.includes(s.hash)).reduce((a, s) => a + s.value, 0);

function isPred(v: string): Pred | null {
  switch (v) {
    case 'weapon': return (i) => i.item_type === 3;
    case 'armor': return (i) => i.item_type === 2;
    case 'exotic': return (i) => i.tier === 6;
    case 'legendary': return (i) => i.tier === 5;
    case 'rare': return (i) => i.tier === 4;
    case 'dupe': return (i, c) => (c.dupes.get(i.hash) ?? 0) > 1;
    case 'equipped': return (i) => i.equipped;
    case 'locked': return (i) => i.locked;
    case 'unlocked': return (i) => !i.locked;
    case 'wishlist': case 'godroll': return (i) => i.wish;
    case 'masterwork': return (i) => i.masterwork;
    case 'postmaster': return (i) => i.postmaster;
    case 'vault': return (i) => i.owner === 'vault';
    case 'kinetic': return (i) => i.bucket === B.KINETIC;
    case 'energy': return (i) => i.bucket === B.ENERGY;
    case 'power': case 'heavy': return (i) => i.bucket === B.POWER;
    case 'ghost': return (i) => i.bucket === B.GHOST;
    case 'bounty': return (i) => i.item_type === 26;
    case 'quest': return (i) => i.item_type === 12;
  }
  if (v in ELEMENTS) return (i) => WEAPON_BUCKETS.includes(i.bucket as never) && i.element === ELEMENTS[v];
  return null;
}

function tokenPred(tok: string): Pred {
  const [key, ...rest] = tok.split(':');
  const val = rest.join(':').toLowerCase();
  if (rest.length) {
    switch (key.toLowerCase()) {
      case 'is': return isPred(val) ?? (() => false);
      case 'tag': return (i, c) => (val === 'none' ? !c.tags[i.id]?.tag : c.tags[i.id]?.tag === val);
      case 'notes': return (i, c) => (c.tags[i.id]?.notes ?? '').toLowerCase().includes(val);
      case 'power': return (i) => compare(i.power, val);
      case 'class': return (i) => i.class_type === CLASSES[val];
      case 'total': return (i) => i.item_type === 2 && compare(statTotal(i), val);
      case 'stat': {
        const [name, expr] = [rest[0].toLowerCase(), rest.slice(1).join(':')];
        const hash = STAT_KEYS[name];
        return (i) => hash !== undefined && compare(i.stats.find((s) => s.hash === hash)?.value ?? 0, expr);
      }
    }
  }
  const text = tok.toLowerCase();
  return (i) => i.name.toLowerCase().includes(text) || i.type_name.toLowerCase().includes(text);
}

/** Baut aus der Suchanfrage einen Filter. Leere Anfrage = alles passt. */
export function parseSearch(query: string): Pred {
  const preds = tokenize(query.trim()).map((t) => {
    const neg = t.startsWith('-') && t.length > 1;
    const p = tokenPred(neg ? t.slice(1) : t);
    return neg ? ((i: DItem, c: SearchCtx) => !p(i, c)) : p;
  });
  return (i, c) => preds.every((p) => p(i, c));
}

export function dupeMap(items: DItem[]): Map<number, number> {
  const m = new Map<number, number>();
  for (const i of items) if (i.item_type === 2 || i.item_type === 3) m.set(i.hash, (m.get(i.hash) ?? 0) + 1);
  return m;
}
