//! Loadout-Optimierer für Armor 3.0: sechs Werte (Waffen, Gesundheit, Klasse,
//! Granate, Super, Nahkampf) von 0 bis 200. Sucht Rüstungskombinationen
//! (Helm, Arme, Brust, Beine, Klassen-Item) mit höchstens einem Exotic,
//! die alle Mindestwerte erfüllen – optional mit Stat-Mods (+10 pro Teil).

use super::inventory::{Inventory, Item};
use super::{buckets, ARMOR_STATS};
use serde::{Deserialize, Serialize};

pub const MAX_STAT: i64 = 200;
pub const MOD_BONUS: i64 = 10;

#[derive(Deserialize, Clone, Debug)]
pub struct Request {
    pub class_type: i64,
    pub mins: [i64; 6],
    /// None = egal, Some(0) = kein Exotic, Some(hash) = dieses Exotic
    pub exotic: Option<u32>,
    pub use_mods: bool,
    /// Nur Items ohne Tag "junk"
    pub exclude: Vec<String>,
    pub limit: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct Result {
    pub items: [String; 5],
    pub stats: [i64; 6],
    /// Verteilung der Stat-Mods (Anzahl +10 pro Wert)
    pub mods: [u8; 6],
    pub total: i64,
}

#[derive(Serialize, Debug)]
pub struct Output {
    pub results: Vec<Result>,
    pub checked: u64,
    pub matching: u64,
}

#[derive(Clone)]
struct Piece {
    id: String,
    exotic: bool,
    hash: u32,
    stats: [i64; 6],
}

fn stats_of(i: &Item) -> [i64; 6] {
    let mut s = [0; 6];
    for (k, h) in ARMOR_STATS.iter().enumerate() {
        s[k] = i.stats.iter().find(|st| st.hash == *h).map(|st| st.value).unwrap_or(0);
    }
    s
}

/// Entfernt Teile, die in allen Werten schlechter oder gleich einem anderen sind (gleicher Exotic-Status).
fn prune(mut list: Vec<Piece>, cap: usize) -> Vec<Piece> {
    let snapshot = list.clone();
    list.retain(|p| {
        !snapshot.iter().any(|q| {
            q.id != p.id && q.exotic == p.exotic && (p.exotic == false || q.hash == p.hash)
                && q.stats.iter().zip(p.stats.iter()).all(|(a, b)| a >= b)
                && q.stats != p.stats
        })
    });
    // Begrenzen, damit die Rechnung schnell bleibt: beste nach Summe, Exotics getrennt
    list.sort_by_key(|p| -p.stats.iter().sum::<i64>());
    let (mut ex, mut leg): (Vec<Piece>, Vec<Piece>) = list.into_iter().partition(|p| p.exotic);
    ex.truncate(cap);
    leg.truncate(cap);
    leg.extend(ex);
    leg
}

/// Verteilt bis zu 5 Stat-Mods (+10) auf die Werte, die am Minimum fehlen.
fn apply_mods(base: [i64; 6], mins: &[i64; 6], use_mods: bool) -> Option<([i64; 6], [u8; 6])> {
    let mut s = base;
    let mut mods = [0u8; 6];
    let mut left = if use_mods { 5 } else { 0 };
    for k in 0..6 {
        while s[k] < mins[k] {
            if left == 0 {
                return None;
            }
            s[k] = (s[k] + MOD_BONUS).min(MAX_STAT);
            mods[k] += 1;
            left -= 1;
        }
    }
    for v in s.iter_mut() {
        *v = (*v).min(MAX_STAT);
    }
    Some((s, mods))
}

pub fn optimize(inv: &Inventory, req: &Request) -> Output {
    let slots = buckets::ARMOR;
    let mut per: Vec<Vec<Piece>> = slots
        .iter()
        .map(|b| {
            let list: Vec<Piece> = inv
                .items
                .iter()
                .filter(|i| i.item_type == 2 && i.bucket == *b && (i.class_type == req.class_type || i.class_type == 3) && !req.exclude.contains(&i.id))
                .filter(|i| match req.exotic {
                    Some(0) => i.tier != 6,
                    Some(h) => i.tier != 6 || i.hash == h,
                    None => true,
                })
                .map(|i| Piece { id: i.id.clone(), exotic: i.tier == 6, hash: i.hash, stats: stats_of(i) })
                .collect();
            prune(list, 40)
        })
        .collect();
    // Gewähltes Exotic muss in genau einem Fach stecken
    let need_exotic = matches!(req.exotic, Some(h) if h != 0);
    if per.iter().any(|l| l.is_empty()) {
        return Output { results: vec![], checked: 0, matching: 0 };
    }
    for l in per.iter_mut() {
        l.sort_by_key(|p| p.exotic);
    }

    let mut results: Vec<Result> = vec![];
    let (mut checked, mut matching) = (0u64, 0u64);
    let limit = req.limit.clamp(1, 500);
    for a in &per[0] {
        for b in &per[1] {
            let ex_ab = a.exotic as u8 + b.exotic as u8;
            if ex_ab > 1 { continue; }
            for c in &per[2] {
                let ex_abc = ex_ab + c.exotic as u8;
                if ex_abc > 1 { continue; }
                for d in &per[3] {
                    let ex_abcd = ex_abc + d.exotic as u8;
                    if ex_abcd > 1 { continue; }
                    for e in &per[4] {
                        let ex = ex_abcd + e.exotic as u8;
                        if ex > 1 || (need_exotic && ex == 0) { continue; }
                        checked += 1;
                        let mut base = [0i64; 6];
                        for p in [a, b, c, d, e] {
                            for k in 0..6 { base[k] += p.stats[k]; }
                        }
                        let Some((stats, mods)) = apply_mods(base, &req.mins, req.use_mods) else { continue };
                        matching += 1;
                        // Sortierung nach Grundwerten – Mods sollen das Ergebnis nicht künstlich aufblähen
                        let total: i64 = base.iter().map(|v| (*v).min(MAX_STAT)).sum();
                        if results.len() >= limit && results.last().is_some_and(|r| r.total >= total) {
                            continue;
                        }
                        results.push(Result { items: [a.id.clone(), b.id.clone(), c.id.clone(), d.id.clone(), e.id.clone()], stats, mods, total });
                        results.sort_by(|x, y| y.total.cmp(&x.total));
                        results.truncate(limit);
                    }
                }
            }
        }
    }
    Output { results, checked, matching }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destiny::inventory::Stat;

    fn armor(id: &str, bucket: u32, exotic: bool, v: [i64; 6]) -> Item {
        Item {
            id: id.into(), item_type: 2, bucket, class_type: 0, tier: if exotic { 6 } else { 5 }, hash: if exotic { 999 } else { 1 },
            stats: ARMOR_STATS.iter().zip(v).map(|(h, value)| Stat { hash: *h, name: String::new(), value }).collect(),
            ..Default::default()
        }
    }

    fn inv() -> Inventory {
        let mut items = vec![];
        for (n, b) in buckets::ARMOR.iter().enumerate() {
            items.push(armor(&format!("l{n}a"), *b, false, [10, 30, 10, 20, 5, 5]));
            items.push(armor(&format!("l{n}b"), *b, false, [5, 20, 30, 10, 10, 5]));
            items.push(armor(&format!("l{n}c"), *b, false, [4, 19, 29, 9, 9, 4])); // wird weggekürzt (schlechter als b)
        }
        items.push(armor("ex", buckets::CHEST, true, [10, 40, 10, 30, 10, 10]));
        Inventory { items, vault_max: 700, ..Default::default() }
    }

    fn req(mins: [i64; 6], exotic: Option<u32>, use_mods: bool) -> Request {
        Request { class_type: 0, mins, exotic, use_mods, exclude: vec![], limit: 50 }
    }

    #[test]
    fn mindestwerte_und_exotic() {
        let out = optimize(&inv(), &req([0, 150, 0, 0, 0, 0], None, false));
        assert!(out.matching > 0);
        let best = &out.results[0];
        assert!(best.stats[1] >= 150);
        // höchstens ein Exotic
        assert!(best.items.iter().filter(|i| *i == "ex").count() <= 1);
        assert!(!best.items.iter().any(|i| i.ends_with('c')), "dominierte Teile werden entfernt");
    }

    #[test]
    fn exotic_erzwingen_und_verbieten() {
        let with = optimize(&inv(), &req([0; 6], Some(999), false));
        assert!(with.results.iter().all(|r| r.items.contains(&"ex".to_string())));
        let without = optimize(&inv(), &req([0; 6], Some(0), false));
        assert!(without.results.iter().all(|r| !r.items.contains(&"ex".to_string())));
    }

    #[test]
    fn mods_fuellen_luecken() {
        // Waffen max. 50 ohne Mods (5x10) -> mit Mods 60 erreichbar
        let no = optimize(&inv(), &req([60, 0, 0, 0, 0, 0], Some(0), false));
        assert_eq!(no.matching, 0);
        let yes = optimize(&inv(), &req([60, 0, 0, 0, 0, 0], Some(0), true));
        assert!(yes.matching > 0);
        assert!(yes.results.iter().all(|r| r.stats[0] >= 60));
        assert!(yes.results.iter().any(|r| r.mods[0] == 1));
    }

    #[test]
    fn werte_maximal_200() {
        let (s, _) = apply_mods([195, 0, 0, 0, 0, 0], &[200, 0, 0, 0, 0, 0], true).unwrap();
        assert_eq!(s[0], 200);
    }
}
