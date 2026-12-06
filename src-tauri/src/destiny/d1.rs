//! Destiny 1 über die alte d1-Schnittstelle (nur PlayStation und Xbox).
//! Inventar ansehen funktioniert; Verschieben und Ausrüsten so weit Bungie es noch zulässt.

use super::inventory::{Bucket, Character, Inventory, Item, Stat};
use super::manifest::Manifest;
use super::{api, DestinyState};
use serde_json::Value;
use std::collections::HashSet;

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Sucht unter den Konsolen-Mitgliedschaften ein Konto mit Destiny-1-Charakteren.
pub async fn load(http: &reqwest::Client, st: &DestinyState, memberships: &Value, m: &Manifest) -> Result<Inventory, String> {
    let mut last_err = "Kein Destiny-1-Konto gefunden (nur PlayStation/Xbox).".to_string();
    for mb in memberships["destinyMemberships"].as_array().into_iter().flatten() {
        let mt = mb["membershipType"].as_i64().unwrap_or(0);
        if mt != 1 && mt != 2 {
            continue;
        }
        let mid = s(&mb["membershipId"]);
        match api::get(http, st, &format!("/d1/Platform/Destiny/{mt}/Account/{mid}/Items/"), true).await {
            Ok(items) => {
                let summary = api::get(http, st, &format!("/d1/Platform/Destiny/{mt}/Account/{mid}/Summary/"), true).await?;
                return Ok(parse(&summary["data"], &items["data"], m, mt, &mid));
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

pub fn parse(summary: &Value, items: &Value, m: &Manifest, mt: i64, mid: &str) -> Inventory {
    let chars: Vec<Character> = summary["characters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Character {
            id: s(&c["characterBase"]["characterId"]),
            class_type: c["characterBase"]["classType"].as_i64().unwrap_or(0),
            light: c["characterBase"]["powerLevel"].as_i64().unwrap_or(0),
            emblem: api::icon(c["emblemPath"].as_str().unwrap_or("")),
            emblem_bg: api::icon(c["backgroundPath"].as_str().unwrap_or("")),
            last_played: s(&c["characterBase"]["dateLastPlayed"]),
        })
        .collect();

    let mut list = vec![];
    for raw in items["items"].as_array().into_iter().flatten() {
        let Some(hash) = raw["itemHash"].as_u64() else { continue };
        let Some(def) = m.item(hash as u32) else { continue };
        let item_type = def["itemType"].as_i64().unwrap_or(0);
        if item_type != 2 && item_type != 3 {
            continue;
        }
        let idx = raw["characterIndex"].as_i64().unwrap_or(-1);
        let owner = if idx < 0 { "vault".to_string() } else { chars.get(idx as usize).map(|c| c.id.clone()).unwrap_or_else(|| "vault".into()) };
        let id = s(&raw["itemId"]);
        list.push(Item {
            id: if id.is_empty() || id == "0" { format!("h{hash}-{owner}") } else { id },
            instanced: true,
            hash: hash as u32,
            name: s(&def["itemName"]),
            icon: api::icon(def["icon"].as_str().unwrap_or("")),
            tier: def["tierType"].as_i64().unwrap_or(0),
            item_type,
            type_name: s(&def["itemTypeName"]),
            bucket: def["bucketTypeHash"].as_u64().unwrap_or(0) as u32,
            owner,
            equipped: raw["isEquipped"].as_bool().unwrap_or(false),
            power: raw["primaryStat"]["value"].as_i64().unwrap_or(0),
            element: raw["damageType"].as_i64().unwrap_or(0),
            class_type: def["classType"].as_i64().unwrap_or(3),
            locked: raw["locked"].as_bool().unwrap_or(false),
            quantity: raw["stackSize"].as_i64().unwrap_or(1),
            transferable: !def["nonTransferrable"].as_bool().unwrap_or(false),
            equippable: def["equippable"].as_bool().unwrap_or(true),
            stats: raw["stats"].as_array().into_iter().flatten().filter_map(|st| {
                let h = st["statHash"].as_u64()? as u32;
                let name = m.def("DestinyStatDefinition", h).map(|d| s(&d["statName"])).unwrap_or_default();
                (!name.is_empty()).then(|| Stat { hash: h, name, value: st["value"].as_i64().unwrap_or(0) })
            }).collect(),
            ..Default::default()
        });
    }
    let present: HashSet<u32> = list.iter().map(|i| i.bucket).collect();
    let mut buckets: Vec<Bucket> = present
        .into_iter()
        .map(|h| {
            let d = m.def("DestinyInventoryBucketDefinition", h);
            Bucket {
                hash: h,
                name: d.as_ref().map(|d| s(&d["bucketName"])).unwrap_or_default(),
                order: d.as_ref().and_then(|d| d["bucketOrder"].as_u64()).unwrap_or(99) as usize,
            }
        })
        .collect();
    buckets.sort_by_key(|b| b.order);
    let vault_used = list.iter().filter(|i| i.owner == "vault").count();
    Inventory {
        version: 1,
        membership_type: mt,
        membership_id: mid.to_string(),
        characters: chars,
        items: list,
        buckets,
        vault_used,
        vault_max: 216,
        fetched_at: crate::db::now(),
    }
}
