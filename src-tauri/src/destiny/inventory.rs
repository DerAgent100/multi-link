//! Wandelt die Bungie-Profilantwort in ein übersichtliches Inventar-Modell um.

use super::manifest::Manifest;
use super::wishlist::Wishlist;
use super::{api, buckets, ARMOR_STATS};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

/// Komponenten der Profilabfrage:
/// 100 Profil, 102 Tresor, 104 Profil-Fortschritt, 200 Charaktere, 201 Charakter-Inventar,
/// 202 Charakter-Fortschritt, 205 Ausrüstung, 300 Instanzen, 301 Ziele, 304 Werte,
/// 305 Sockel, 310 austauschbare Perks
pub const PROFILE_COMPONENTS: &str = "100,102,104,200,201,202,205,300,301,304,305,310";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Character {
    pub id: String,
    pub class_type: i64,
    pub light: i64,
    pub emblem: String,
    pub emblem_bg: String,
    pub last_played: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Stat {
    pub hash: u32,
    pub name: String,
    pub value: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Perk {
    pub hash: u32,
    pub name: String,
    pub icon: String,
    pub desc: String,
    /// 0 Perk, 1 Mod, 2 Meisterwerk, 3 Eigenschaft (Rahmen/Intrinsisch)
    pub kind: u8,
    /// Teil eines Wunschlisten-Rolls
    pub wish: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Objective {
    pub desc: String,
    pub progress: i64,
    pub total: i64,
    pub complete: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Item {
    /// Instanz-ID; für nicht-instanzierte Items "h<hash>-<owner>"
    pub id: String,
    pub instanced: bool,
    pub hash: u32,
    pub name: String,
    pub icon: String,
    pub watermark: String,
    pub tier: i64,
    pub item_type: i64,
    pub sub_type: i64,
    pub type_name: String,
    pub bucket: u32,
    /// Charakter-ID oder "vault"
    pub owner: String,
    pub equipped: bool,
    pub postmaster: bool,
    pub power: i64,
    pub element: i64,
    pub class_type: i64,
    pub locked: bool,
    pub masterwork: bool,
    pub quantity: i64,
    pub transferable: bool,
    pub equippable: bool,
    pub stats: Vec<Stat>,
    pub perks: Vec<Perk>,
    pub wish: bool,
    pub objectives: Vec<Objective>,
    pub collectible: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Bucket {
    pub hash: u32,
    pub name: String,
    pub order: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Inventory {
    pub version: u8,
    pub membership_type: i64,
    pub membership_id: String,
    pub characters: Vec<Character>,
    pub items: Vec<Item>,
    pub buckets: Vec<Bucket>,
    pub vault_used: usize,
    pub vault_max: usize,
    pub fetched_at: i64,
}

impl Inventory {
    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
    pub fn item_mut(&mut self, id: &str) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }
    /// Anzahl Items im Fach eines Charakters (ohne Postmeister), inkl. ausgerüstetem
    pub fn count_in(&self, owner: &str, bucket: u32) -> usize {
        self.items.iter().filter(|i| i.owner == owner && i.bucket == bucket && !i.postmaster).count()
    }
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Item-Typen, die im Inventar angezeigt werden
fn relevant(def: &Value) -> bool {
    // 2 Rüstung, 3 Waffe, 8 Engramm, 12 Quest, 16 Unterklasse, 21 Schiff, 22 Sparrow, 24 Geist, 26 Bounty
    matches!(def["itemType"].as_i64().unwrap_or(0), 2 | 3 | 8 | 12 | 16 | 21 | 22 | 24 | 26)
}

/// Sockel-Plug einordnen; None = nicht anzeigen (Shader, Ornamente, Tracker, leer)
fn plug_kind(def: &Value) -> Option<u8> {
    let cat = def["plug"]["plugCategoryIdentifier"].as_str().unwrap_or("").to_lowercase();
    let name = def["displayProperties"]["name"].as_str().unwrap_or("");
    if name.is_empty()
        || ["shader", "skins", "tracker", "crafting", "memento", "v400.empty", "transmat", "emote"].iter().any(|x| cat.contains(x))
    {
        return None;
    }
    if cat.contains("masterwork") {
        return Some(2);
    }
    if cat.contains("intrinsics") || cat.contains("frame") {
        return Some(3);
    }
    if def["itemType"].as_i64() == Some(19) || cat.contains("enhancements") || cat.contains("armor_mod") {
        return Some(1);
    }
    Some(0)
}

pub struct Ctx<'a> {
    pub m: &'a Manifest,
    pub wish: &'a Wishlist,
    pub r: &'a Value,
}

impl Ctx<'_> {
    fn component(&self, name: &str, iid: &str) -> &Value {
        &self.r["itemComponents"][name]["data"][iid]
    }

    fn build_item(&self, raw: &Value, owner: &str, equipped: bool) -> Option<Item> {
        let hash = raw["itemHash"].as_u64()? as u32;
        let def = self.m.item(hash)?;
        if def["redacted"].as_bool().unwrap_or(false) || !relevant(&def) {
            return None;
        }
        let iid = raw["itemInstanceId"].as_str().map(String::from);
        let raw_bucket = raw["bucketHash"].as_u64().unwrap_or(0) as u32;
        let def_bucket = def["inventory"]["bucketTypeHash"].as_u64().unwrap_or(0) as u32;
        let postmaster = raw_bucket == buckets::POSTMASTER;
        let state = raw["state"].as_i64().unwrap_or(0);
        let item_type = def["itemType"].as_i64().unwrap_or(0);

        let mut it = Item {
            id: iid.clone().unwrap_or_else(|| format!("h{hash}-{owner}")),
            instanced: iid.is_some(),
            hash,
            name: s(&def["displayProperties"]["name"]),
            icon: api::icon(def["displayProperties"]["icon"].as_str().unwrap_or("")),
            watermark: api::icon(def["iconWatermark"].as_str().unwrap_or("")),
            tier: def["inventory"]["tierType"].as_i64().unwrap_or(0),
            item_type,
            sub_type: def["itemSubType"].as_i64().unwrap_or(0),
            type_name: s(&def["itemTypeDisplayName"]),
            bucket: def_bucket,
            owner: owner.to_string(),
            equipped,
            postmaster,
            class_type: def["classType"].as_i64().unwrap_or(3),
            locked: state & 1 != 0,
            masterwork: state & 4 != 0,
            quantity: raw["quantity"].as_i64().unwrap_or(1),
            transferable: raw["transferStatus"].as_i64().unwrap_or(0) & 2 == 0 && !def["nonTransferrable"].as_bool().unwrap_or(false),
            equippable: def["equippable"].as_bool().unwrap_or(false),
            collectible: def["collectibleHash"].as_u64().unwrap_or(0) as u32,
            ..Default::default()
        };

        if let Some(iid) = &iid {
            let inst = self.component("instances", iid);
            it.power = inst["primaryStat"]["value"].as_i64().unwrap_or(0);
            it.element = inst["damageType"].as_i64().unwrap_or(0);

            // Werte
            if let Some(stats) = self.component("stats", iid)["stats"].as_object() {
                let mut list: Vec<Stat> = stats
                    .iter()
                    .filter_map(|(k, v)| {
                        let h: u32 = k.parse().ok()?;
                        let sdef = self.m.def("DestinyStatDefinition", h)?;
                        let name = s(&sdef["displayProperties"]["name"]);
                        if name.is_empty() {
                            return None;
                        }
                        Some(Stat { hash: h, name, value: v["value"].as_i64().unwrap_or(0) })
                    })
                    .collect();
                // Rüstung: feste Reihenfolge der Armor-3.0-Werte
                list.sort_by_key(|st| ARMOR_STATS.iter().position(|a| *a == st.hash).unwrap_or(99 + st.hash as usize % 100));
                it.stats = list;
            }

            // Perks (aktuelle Sockel) + mögliche Perks für die Wunschliste
            let mut plug_set: HashSet<u32> = HashSet::new();
            if let Some(sockets) = self.component("sockets", iid)["sockets"].as_array() {
                for sk in sockets {
                    let Some(ph) = sk["plugHash"].as_u64() else { continue };
                    let ph = ph as u32;
                    plug_set.insert(ph);
                    if !sk["isVisible"].as_bool().unwrap_or(true) {
                        continue;
                    }
                    let Some(pdef) = self.m.item(ph) else { continue };
                    let Some(kind) = plug_kind(&pdef) else { continue };
                    it.perks.push(Perk {
                        hash: ph,
                        name: s(&pdef["displayProperties"]["name"]),
                        icon: api::icon(pdef["displayProperties"]["icon"].as_str().unwrap_or("")),
                        desc: s(&pdef["displayProperties"]["description"]),
                        kind,
                        wish: false,
                    });
                }
            }
            if let Some(plugs) = self.component("reusablePlugs", iid)["plugs"].as_object() {
                for list in plugs.values() {
                    for p in list.as_array().into_iter().flatten() {
                        if let Some(h) = p["plugItemHash"].as_u64() {
                            plug_set.insert(h as u32);
                        }
                    }
                }
            }
            if item_type == 3 {
                if let Some(roll) = self.wish.matches(hash, &plug_set) {
                    it.wish = true;
                    for p in it.perks.iter_mut() {
                        p.wish = roll.contains(&p.hash);
                    }
                }
            }

            // Ziele (Bounties, Quests)
            if let Some(objs) = self.component("objectives", iid)["objectives"].as_array() {
                it.objectives = objs
                    .iter()
                    .map(|o| {
                        let odef = o["objectiveHash"].as_u64().and_then(|h| self.m.def("DestinyObjectiveDefinition", h as u32));
                        Objective {
                            desc: odef.map(|d| s(&d["progressDescription"])).unwrap_or_default(),
                            progress: o["progress"].as_i64().unwrap_or(0),
                            total: o["completionValue"].as_i64().unwrap_or(1).max(1),
                            complete: o["complete"].as_bool().unwrap_or(false),
                        }
                    })
                    .collect();
            }
        }
        Some(it)
    }
}

pub fn parse(r: &Value, m: &Manifest, wish: &Wishlist, membership_type: i64, membership_id: &str) -> Inventory {
    let ctx = Ctx { m, wish, r };
    let mut inv = Inventory {
        version: 2,
        membership_type,
        membership_id: membership_id.to_string(),
        vault_max: buckets::VAULT_CAPACITY,
        fetched_at: crate::db::now(),
        ..Default::default()
    };

    // Charaktere, zuletzt gespielter zuerst
    if let Some(chars) = r["characters"]["data"].as_object() {
        let mut list: Vec<Character> = chars
            .values()
            .map(|c| Character {
                id: s(&c["characterId"]),
                class_type: c["classType"].as_i64().unwrap_or(0),
                light: c["light"].as_i64().unwrap_or(0),
                emblem: api::icon(c["emblemPath"].as_str().unwrap_or("")),
                emblem_bg: api::icon(c["emblemBackgroundPath"].as_str().unwrap_or("")),
                last_played: s(&c["dateLastPlayed"]),
            })
            .collect();
        list.sort_by(|a, b| b.last_played.cmp(&a.last_played));
        inv.characters = list;
    }

    // Tresor
    for raw in r["profileInventory"]["data"]["items"].as_array().into_iter().flatten() {
        if raw["bucketHash"].as_u64() == Some(buckets::VAULT as u64) {
            if let Some(it) = ctx.build_item(raw, "vault", false) {
                inv.items.push(it);
            }
            inv.vault_used += 1;
        }
    }
    // Charaktere: Inventar + Ausrüstung
    for c in inv.characters.clone() {
        for raw in r["characterInventories"]["data"][&c.id]["items"].as_array().into_iter().flatten() {
            if let Some(it) = ctx.build_item(raw, &c.id, false) {
                inv.items.push(it);
            }
        }
        for raw in r["characterEquipment"]["data"][&c.id]["items"].as_array().into_iter().flatten() {
            if let Some(it) = ctx.build_item(raw, &c.id, true) {
                inv.items.push(it);
            }
        }
    }

    // Fächer mit Namen aus dem Manifest
    let present: HashSet<u32> = inv.items.iter().map(|i| i.bucket).collect();
    let mut bl: Vec<Bucket> = present
        .into_iter()
        .filter_map(|h| {
            let d = m.def("DestinyInventoryBucketDefinition", h);
            let name = d.as_ref().map(|d| s(&d["displayProperties"]["name"])).unwrap_or_default();
            let order = buckets::ORDER.iter().position(|b| *b == h).unwrap_or(50 + d.as_ref().and_then(|d| d["bucketOrder"].as_u64()).unwrap_or(0) as usize);
            Some(Bucket { hash: h, name, order })
        })
        .collect();
    bl.sort_by_key(|b| b.order);
    inv.buckets = bl;
    inv
}

/// Mitgliedschaft wählen (Cross-Save beachten)
pub fn pick_membership(resp: &Value) -> Option<(i64, String)> {
    let list = resp["destinyMemberships"].as_array()?;
    let primary = resp["primaryMembershipId"].as_str();
    let pick = list
        .iter()
        .find(|m| primary.is_some() && m["membershipId"].as_str() == primary)
        .or_else(|| list.iter().find(|m| m["crossSaveOverride"].as_i64() == m["membershipType"].as_i64() && m["crossSaveOverride"].as_i64() != Some(0)))
        .or_else(|| list.first())?;
    Some((pick["membershipType"].as_i64()?, s(&pick["membershipId"])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destiny::manifest::test_manifest;
    use serde_json::json;

    fn sample() -> (Manifest, Value) {
        let m = test_manifest(&[
            ("DestinyInventoryItemDefinition", 10, json!({"displayProperties": {"name": "Ace of Spades", "icon": "/a.png"}, "itemType": 3, "itemTypeDisplayName": "Handfeuerwaffe", "inventory": {"bucketTypeHash": buckets::KINETIC, "tierType": 6}, "equippable": true, "classType": 3})),
            ("DestinyInventoryItemDefinition", 20, json!({"displayProperties": {"name": "Helm X"}, "itemType": 2, "inventory": {"bucketTypeHash": buckets::HELMET, "tierType": 5}, "equippable": true, "classType": 0})),
            ("DestinyInventoryItemDefinition", 30, json!({"displayProperties": {"name": "Glimmer"}, "itemType": 0, "inventory": {"bucketTypeHash": 1}})),
            ("DestinyInventoryItemDefinition", 500, json!({"displayProperties": {"name": "Memento Mori"}, "itemType": 19, "plug": {"plugCategoryIdentifier": "frames"}})),
            ("DestinyStatDefinition", ARMOR_STATS[1], json!({"displayProperties": {"name": "Gesundheit"}})),
            ("DestinyInventoryBucketDefinition", buckets::KINETIC, json!({"displayProperties": {"name": "Kinetik"}})),
        ]);
        let r = json!({
            "characters": {"data": {"c1": {"characterId": "c1", "classType": 0, "light": 2010, "dateLastPlayed": "2026-12-01"}}},
            "profileInventory": {"data": {"items": [
                {"itemHash": 20, "itemInstanceId": "i2", "bucketHash": buckets::VAULT, "state": 1},
                {"itemHash": 30, "bucketHash": buckets::VAULT}
            ]}},
            "characterInventories": {"data": {"c1": {"items": []}}},
            "characterEquipment": {"data": {"c1": {"items": [{"itemHash": 10, "itemInstanceId": "i1", "bucketHash": buckets::KINETIC}]}}},
            "itemComponents": {
                "instances": {"data": {"i1": {"primaryStat": {"value": 2010}, "damageType": 1}}},
                "stats": {"data": {"i2": {"stats": {"392767087": {"value": 150}}}}},
                "sockets": {"data": {"i1": {"sockets": [{"plugHash": 500, "isVisible": true}]}}}
            }
        });
        (m, r)
    }

    #[test]
    fn profil_wird_eingelesen() {
        let (m, r) = sample();
        let mut wish = Wishlist::default();
        wish.parse_into("dimwishlist:item=10&perks=500");
        let inv = parse(&r, &m, &wish, 3, "m1");
        assert_eq!(inv.characters.len(), 1);
        assert_eq!(inv.items.len(), 2, "Glimmer wird nicht angezeigt");
        let ace = inv.item("i1").unwrap();
        assert!(ace.equipped);
        assert_eq!(ace.owner, "c1");
        assert_eq!(ace.power, 2010);
        assert!(ace.wish);
        assert!(ace.perks[0].wish);
        let helm = inv.item("i2").unwrap();
        assert_eq!(helm.owner, "vault");
        assert!(helm.locked);
        assert_eq!(helm.stats[0].value, 150);
        assert_eq!(inv.vault_used, 2);
        assert_eq!(inv.buckets.iter().find(|b| b.hash == buckets::KINETIC).unwrap().name, "Kinetik");
    }

    #[test]
    fn cross_save_mitgliedschaft() {
        let r = json!({"destinyMemberships": [
            {"membershipType": 2, "membershipId": "psn", "crossSaveOverride": 3},
            {"membershipType": 3, "membershipId": "steam", "crossSaveOverride": 3}
        ]});
        assert_eq!(pick_membership(&r), Some((3, "steam".into())));
    }
}
