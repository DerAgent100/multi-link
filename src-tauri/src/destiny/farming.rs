//! Farming-Modus: Während Destiny 2 läuft, werden Waffen und Rüstung vom aktuellen
//! Charakter in den Tresor geräumt, damit Platz für neue Beute bleibt.
//! Favoriten, „Behalten“ und gesperrte Items bleiben, ausgerüstete sowieso.

use super::actions::Step;
use super::inventory::Inventory;
use super::buckets;
use std::collections::HashSet;

/// Ab dieser Anzahl (inkl. ausgerüstet) wird geräumt – bis auf `KEEP` Items.
pub const TRIGGER: usize = 9;
pub const KEEP: usize = 7;

pub fn plan(inv: &Inventory, protected: &HashSet<String>) -> Vec<Step> {
    plan_with(inv, protected, TRIGGER, KEEP)
}

/// `trigger`: ab wie vielen Items geräumt wird, `keep`: wie viele bleiben (inkl. ausgerüstet)
pub fn plan_with(inv: &Inventory, protected: &HashSet<String>, trigger: usize, keep: usize) -> Vec<Step> {
    let Some(ch) = inv.characters.first() else { return vec![] };
    let mut steps = vec![];
    let mut free = inv.vault_max.saturating_sub(inv.vault_used);
    for b in buckets::WEAPONS.iter().chain(buckets::ARMOR.iter()) {
        let count = inv.count_in(&ch.id, *b);
        if count < trigger || count <= keep {
            continue;
        }
        let mut candidates: Vec<_> = inv
            .items
            .iter()
            .filter(|i| i.owner == ch.id && i.bucket == *b && !i.equipped && !i.postmaster && !i.locked && i.transferable && !protected.contains(&i.id))
            .collect();
        candidates.sort_by_key(|i| (i.wish, i.power));
        for i in candidates.into_iter().take(count - keep) {
            if free == 0 {
                return steps;
            }
            steps.push(Step::Transfer { item: i.id.clone(), to_vault: true, character: ch.id.clone() });
            free -= 1;
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destiny::inventory::{Character, Item};

    #[test]
    fn raeumt_volle_faecher() {
        let mut items: Vec<Item> = (0..10)
            .map(|n| Item { id: format!("w{n}"), owner: "c1".into(), bucket: buckets::KINETIC, equipped: n == 0, transferable: true, power: n, locked: n == 9, ..Default::default() })
            .collect();
        items.push(Item { id: "a".into(), owner: "c1".into(), bucket: buckets::HELMET, transferable: true, ..Default::default() });
        let inv = Inventory { characters: vec![Character { id: "c1".into(), ..Default::default() }], items, vault_max: 700, ..Default::default() };
        let protected: HashSet<String> = ["w1".to_string()].into();
        let steps = plan(&inv, &protected);
        // 10 Items -> auf 7 reduzieren = 3 Verschiebungen; w0 ausgerüstet, w1 geschützt, w9 gesperrt
        assert_eq!(steps.len(), 3);
        let ids: Vec<String> = steps.iter().map(|s| match s { Step::Transfer { item, .. } => item.clone(), _ => String::new() }).collect();
        assert_eq!(ids, vec!["w2", "w3", "w4"]);
    }
}
