import { describe, expect, it } from 'vitest';
import { compare, dupeMap, parseSearch } from './search';
import { ARMOR_STATS, B, type DItem } from './types';

function item(p: Partial<DItem>): DItem {
  return {
    id: 'x', instanced: true, hash: 1, name: 'Fatebringer', icon: '', watermark: '', tier: 5, item_type: 3, sub_type: 0,
    type_name: 'Handfeuerwaffe', bucket: B.KINETIC, owner: 'c1', equipped: false, postmaster: false, power: 2005, element: 1,
    class_type: 3, locked: false, masterwork: false, quantity: 1, transferable: true, equippable: true, stats: [], perks: [],
    wish: false, objectives: [], collectible: 0, ...p,
  };
}

const items = [
  item({ id: 'a', name: 'Fatebringer', power: 2005, wish: true }),
  item({ id: 'b', hash: 2, name: 'Ace of Spades', tier: 6, power: 2010, equipped: true }),
  item({ id: 'c', hash: 3, name: 'Sonnenhelm', item_type: 2, bucket: B.HELMET, class_type: 0, owner: 'vault', stats: [{ hash: ARMOR_STATS[1], name: 'Gesundheit', value: 150 }] }),
  item({ id: 'd', name: 'Fatebringer', power: 1990, element: 3 }),
];
const ctx = { tags: { a: { tag: 'favorite', notes: 'PvP-Hauptwaffe' } }, dupes: dupeMap(items) };
const run = (q: string) => items.filter((i) => parseSearch(q)(i, ctx)).map((i) => i.id);

describe('Inventar-Suche', () => {
  it('Vergleiche', () => {
    expect(compare(2005, '>2000')).toBe(true);
    expect(compare(2005, '<=2005')).toBe(true);
    expect(compare(2005, '2004')).toBe(false);
    expect(compare(1, 'abc')).toBe(false);
  });
  it('leer = alles', () => expect(run('')).toEqual(['a', 'b', 'c', 'd']));
  it('is:-Filter', () => {
    expect(run('is:weapon')).toEqual(['a', 'b', 'd']);
    expect(run('is:exotic')).toEqual(['b']);
    expect(run('is:dupe')).toEqual(['a', 'd']);
    expect(run('is:armor is:vault')).toEqual(['c']);
    expect(run('is:wishlist')).toEqual(['a']);
    expect(run('is:solar')).toEqual(['d']);
  });
  it('power, tag, notes, class, stat', () => {
    expect(run('power:>2000 is:weapon')).toEqual(['a', 'b']);
    expect(run('tag:favorite')).toEqual(['a']);
    expect(run('tag:none is:weapon')).toEqual(['b', 'd']);
    expect(run('notes:pvp')).toEqual(['a']);
    expect(run('class:titan')).toEqual(['c']);
    expect(run('stat:health:>=150')).toEqual(['c']);
    expect(run('total:>100')).toEqual(['c']);
  });
  it('Text, Anführungszeichen und Verneinung', () => {
    expect(run('fate')).toEqual(['a', 'd']);
    expect(run('"ace of"')).toEqual(['b']);
    expect(run('fate -power:<2000')).toEqual(['a']);
    expect(run('-is:weapon')).toEqual(['c']);
  });
});
