//! Verschieben, Ausrüsten und Loadouts anlegen.
//! Zuerst wird ein Plan aus einzelnen Schritten berechnet (am simulierten Inventar),
//! danach werden die Schritte nacheinander bei Bungie ausgeführt.

use super::inventory::Inventory;
use super::{api, buckets, DestinyState};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Step {
    /// Aus dem Postmeister holen
    Pull { item: String, character: String },
    Transfer { item: String, to_vault: bool, character: String },
    Equip { item: String, character: String },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoadoutItem {
    pub id: String,
    pub hash: u32,
    pub equip: bool,
}

const VAULT: &str = "vault";

fn apply(inv: &mut Inventory, step: &Step) {
    match step {
        Step::Pull { item, .. } => {
            if let Some(i) = inv.item_mut(item) {
                i.postmaster = false;
            }
        }
        Step::Transfer { item, to_vault, character } => {
            if let Some(i) = inv.item_mut(item) {
                i.owner = if *to_vault { VAULT.into() } else { character.clone() };
                i.equipped = false;
            }
            if *to_vault { inv.vault_used += 1 } else { inv.vault_used = inv.vault_used.saturating_sub(1) }
        }
        Step::Equip { item, character } => {
            let bucket = inv.item(item).map(|i| i.bucket);
            for i in inv.items.iter_mut().filter(|i| &i.owner == character && Some(i.bucket) == bucket) {
                i.equipped = &i.id == item;
            }
        }
    }
}

fn push(inv: &mut Inventory, steps: &mut Vec<Step>, step: Step) {
    apply(inv, &step);
    steps.push(step);
}

/// Schafft einen Platz im Fach eines Charakters, indem ein unwichtiges Item in den Tresor geht.
fn ensure_space(inv: &mut Inventory, steps: &mut Vec<Step>, character: &str, bucket: u32, protected: &HashSet<String>) -> Result<(), String> {
    if inv.count_in(character, bucket) < buckets::CHAR_CAPACITY {
        return Ok(());
    }
    let victim = inv
        .items
        .iter()
        .filter(|i| i.owner == character && i.bucket == bucket && !i.equipped && !i.postmaster && i.transferable && !protected.contains(&i.id))
        .min_by_key(|i| (i.locked, i.tier == 6, i.power))
        .map(|i| i.id.clone())
        .ok_or("Kein Platz im Fach und nichts zum Wegräumen gefunden.")?;
    if inv.vault_used >= inv.vault_max {
        return Err("Der Tresor ist voll.".into());
    }
    push(inv, steps, Step::Transfer { item: victim, to_vault: true, character: character.into() });
    Ok(())
}

/// Sucht ein Ersatz-Item zum Ausrüsten, damit das aktuell ausgerüstete weg kann.
fn replacement(inv: &Inventory, character: &str, bucket: u32, exclude: &str, avoid_exotic: bool, protected: &HashSet<String>) -> Option<String> {
    inv.items
        .iter()
        .filter(|i| i.owner == character && i.bucket == bucket && !i.equipped && !i.postmaster && i.equippable && i.id != exclude && !protected.contains(&i.id))
        .filter(|i| !(avoid_exotic && i.tier == 6))
        .max_by_key(|i| (i.tier != 6, i.power))
        .map(|i| i.id.clone())
}

/// Plant das Verschieben eines Items zu `target` ("vault" oder Charakter-ID), optional ausrüsten.
pub fn plan_move(inv: &mut Inventory, steps: &mut Vec<Step>, id: &str, target: &str, equip: bool, protected: &HashSet<String>) -> Result<(), String> {
    let it = inv.item(id).cloned().ok_or("Item nicht gefunden – bitte Inventar aktualisieren.")?;
    if target == VAULT && equip {
        return Err("Im Tresor kann nichts ausgerüstet werden.".into());
    }

    if it.postmaster {
        if inv.version == 1 {
            return Err("Postmeister wird bei Destiny 1 nicht unterstützt.".into());
        }
        ensure_space(inv, steps, &it.owner, it.bucket, protected)?;
        push(inv, steps, Step::Pull { item: id.into(), character: it.owner.clone() });
    }

    let owner = inv.item(id).unwrap().owner.clone();
    if owner != target {
        if !it.transferable {
            return Err(format!("„{}“ kann nicht übertragen werden.", it.name));
        }
        // Vom Charakter in den Tresor
        if owner != VAULT {
            if inv.item(id).unwrap().equipped {
                let rep = replacement(inv, &owner, it.bucket, id, true, protected)
                    .or_else(|| replacement(inv, &owner, it.bucket, id, false, protected))
                    .ok_or(format!("„{}“ ist ausgerüstet und es gibt kein Ersatz-Item.", it.name))?;
                push(inv, steps, Step::Equip { item: rep, character: owner.clone() });
            }
            if inv.vault_used >= inv.vault_max {
                return Err("Der Tresor ist voll.".into());
            }
            push(inv, steps, Step::Transfer { item: id.into(), to_vault: true, character: owner.clone() });
        }
        // Vom Tresor zum Ziel-Charakter
        if target != VAULT {
            ensure_space(inv, steps, target, it.bucket, protected)?;
            push(inv, steps, Step::Transfer { item: id.into(), to_vault: false, character: target.into() });
        }
    }

    if equip && !inv.item(id).unwrap().equipped {
        // Nur ein exotisches Item pro Kategorie (Waffe / Rüstung) gleichzeitig
        if it.tier == 6 {
            let other = inv
                .items
                .iter()
                .find(|i| i.owner == target && i.equipped && i.tier == 6 && i.item_type == it.item_type && i.bucket != it.bucket)
                .map(|i| (i.id.clone(), i.bucket));
            if let Some((oid, ob)) = other {
                let rep = replacement(inv, target, ob, &oid, true, protected).ok_or("Ein anderes exotisches Item ist ausgerüstet und es gibt keinen Ersatz.")?;
                push(inv, steps, Step::Equip { item: rep, character: target.into() });
            }
        }
        push(inv, steps, Step::Equip { item: id.into(), character: target.into() });
    }
    Ok(())
}

/// Plant ein ganzes Loadout für einen Charakter.
pub fn plan_loadout(inv: &mut Inventory, items: &[LoadoutItem], character: &str) -> Result<Vec<Step>, String> {
    let mut steps = vec![];
    // Items über Instanz-ID finden, sonst über den Hash (z. B. nach DIM-Import)
    let mut ids = vec![];
    for li in items {
        let id = inv
            .item(&li.id)
            .map(|i| i.id.clone())
            .or_else(|| inv.items.iter().find(|i| i.hash == li.hash && !ids.iter().any(|(x, _): &(String, bool)| x == &i.id)).map(|i| i.id.clone()));
        if let Some(id) = id {
            ids.push((id, li.equip));
        }
    }
    if ids.is_empty() {
        return Err("Keines der Loadout-Items wurde gefunden.".into());
    }
    let protected: HashSet<String> = ids.iter().map(|(i, _)| i.clone()).collect();
    for (id, _) in &ids {
        plan_move(inv, &mut steps, id, character, false, &protected)?;
    }
    for (id, equip) in &ids {
        if *equip {
            plan_move(inv, &mut steps, id, character, true, &protected)?;
        }
    }
    Ok(steps)
}

/// Führt die Schritte bei Bungie aus. Bricht beim ersten Fehler ab und meldet ihn.
pub async fn execute(http: &reqwest::Client, st: &DestinyState, inv: &Inventory, steps: &[Step]) -> Result<usize, String> {
    let d1 = inv.version == 1;
    let mt = inv.membership_type;
    let mut done = 0;
    for step in steps {
        let item = |id: &str| inv.item(id).cloned().unwrap_or_default();
        let (path, body) = match step {
            Step::Pull { item: id, character } => {
                let i = item(id);
                ("/Destiny2/Actions/Items/PullFromPostmaster/".to_string(), json!({"itemReferenceHash": i.hash, "stackSize": i.quantity, "itemId": if i.instanced { id.as_str() } else { "0" }, "characterId": character, "membershipType": mt}))
            }
            Step::Transfer { item: id, to_vault, character } => {
                let i = item(id);
                let path = if d1 { "/d1/Platform/Destiny/TransferItem/" } else { "/Destiny2/Actions/Items/TransferItem/" };
                (path.to_string(), json!({"itemReferenceHash": i.hash, "stackSize": i.quantity, "transferToVault": to_vault, "itemId": if i.instanced { id.as_str() } else { "0" }, "characterId": character, "membershipType": mt}))
            }
            Step::Equip { item: id, character } => {
                let path = if d1 { "/d1/Platform/Destiny/EquipItem/" } else { "/Destiny2/Actions/Items/EquipItem/" };
                (path.to_string(), json!({"itemId": id, "characterId": character, "membershipType": mt}))
            }
        };
        api::action(http, st, &path, body).await.map_err(|e| format!("{e} (nach {done} von {} Schritten)", steps.len()))?;
        done += 1;
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destiny::inventory::Item;

    fn item(id: &str, owner: &str, bucket: u32, equipped: bool, tier: i64, power: i64) -> Item {
        Item { id: id.into(), instanced: true, hash: 1, owner: owner.into(), bucket, equipped, tier, power, item_type: 3, transferable: true, equippable: true, ..Default::default() }
    }

    fn inv(items: Vec<Item>) -> Inventory {
        Inventory { version: 2, items, vault_max: 700, ..Default::default() }
    }

    #[test]
    fn tresor_zu_charakter_mit_ausruesten() {
        let mut i = inv(vec![item("a", "vault", buckets::KINETIC, false, 5, 2000), item("b", "c1", buckets::KINETIC, true, 5, 1990)]);
        let mut s = vec![];
        plan_move(&mut i, &mut s, "a", "c1", true, &HashSet::new()).unwrap();
        assert_eq!(s, vec![
            Step::Transfer { item: "a".into(), to_vault: false, character: "c1".into() },
            Step::Equip { item: "a".into(), character: "c1".into() },
        ]);
        assert!(i.item("a").unwrap().equipped);
        assert!(!i.item("b").unwrap().equipped);
    }

    #[test]
    fn ausgeruestetes_item_bekommt_ersatz() {
        let mut i = inv(vec![item("a", "c1", buckets::KINETIC, true, 5, 2000), item("b", "c1", buckets::KINETIC, false, 5, 1990)]);
        let mut s = vec![];
        plan_move(&mut i, &mut s, "a", "c2", false, &HashSet::new()).unwrap();
        assert_eq!(s[0], Step::Equip { item: "b".into(), character: "c1".into() });
        assert_eq!(s[1], Step::Transfer { item: "a".into(), to_vault: true, character: "c1".into() });
        assert_eq!(s[2], Step::Transfer { item: "a".into(), to_vault: false, character: "c2".into() });
        assert_eq!(i.item("a").unwrap().owner, "c2");
    }

    #[test]
    fn volles_fach_wird_geraeumt() {
        let mut items: Vec<Item> = (0..10).map(|n| item(&format!("x{n}"), "c1", buckets::ENERGY, n == 0, 5, 1900 + n)).collect();
        items.push(item("neu", "vault", buckets::ENERGY, false, 5, 2010));
        let mut i = inv(items);
        let mut s = vec![];
        plan_move(&mut i, &mut s, "neu", "c1", false, &HashSet::new()).unwrap();
        // schwächstes nicht ausgerüstetes Item (x1) geht in den Tresor
        assert_eq!(s[0], Step::Transfer { item: "x1".into(), to_vault: true, character: "c1".into() });
        assert_eq!(i.count_in("c1", buckets::ENERGY), 10);
    }

    #[test]
    fn nur_ein_exotic() {
        let mut i = inv(vec![
            item("ex1", "c1", buckets::KINETIC, true, 6, 2000),
            item("leg", "c1", buckets::KINETIC, false, 5, 1990),
            item("ex2", "c1", buckets::POWER, false, 6, 2000),
            item("pw", "c1", buckets::POWER, true, 5, 2000),
        ]);
        let mut s = vec![];
        plan_move(&mut i, &mut s, "ex2", "c1", true, &HashSet::new()).unwrap();
        assert_eq!(s, vec![
            Step::Equip { item: "leg".into(), character: "c1".into() },
            Step::Equip { item: "ex2".into(), character: "c1".into() },
        ]);
    }

    #[test]
    fn loadout_ueber_hash_gefunden() {
        let mut a = item("a", "vault", buckets::KINETIC, false, 5, 2000);
        a.hash = 77;
        let mut i = inv(vec![a, item("b", "c1", buckets::KINETIC, true, 5, 1990)]);
        let s = plan_loadout(&mut i, &[LoadoutItem { id: "unbekannt".into(), hash: 77, equip: true }], "c1").unwrap();
        assert_eq!(s.len(), 2);
        assert!(i.item("a").unwrap().equipped);
    }

    #[test]
    fn tresor_voll_meldet_fehler() {
        let mut i = inv(vec![item("a", "c1", buckets::KINETIC, false, 5, 2000)]);
        i.vault_used = 700;
        let mut s = vec![];
        assert!(plan_move(&mut i, &mut s, "a", "vault", false, &HashSet::new()).unwrap_err().contains("Tresor"));
    }
}
