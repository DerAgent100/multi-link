//! Import einer DIM-Exportdatei (Einstellungen › Daten exportieren in DIM):
//! übernimmt Tags, Notizen und Loadouts.

use super::actions::LoadoutItem;
use super::store::{Loadout, TagInfo, TAGS};
use serde_json::Value;

#[derive(Default, Debug)]
pub struct DimData {
    pub tags: Vec<(String, TagInfo)>,
    pub loadouts: Vec<Loadout>,
}

fn items(list: &Value, equip: bool) -> Vec<LoadoutItem> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| {
            Some(LoadoutItem {
                id: i["id"].as_str().unwrap_or("0").to_string(),
                hash: i["hash"].as_u64()? as u32,
                equip,
            })
        })
        .collect()
}

pub fn parse(text: &str) -> Result<DimData, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "Keine gültige DIM-Exportdatei (JSON).".to_string())?;
    let mut out = DimData::default();

    for t in v["tags"].as_array().into_iter().flatten() {
        // Neuere Exporte: {"annotation": {...}} – ältere: direkt
        let a = if t["annotation"].is_object() { &t["annotation"] } else { t };
        let Some(id) = a["id"].as_str() else { continue };
        let tag = a["tag"].as_str().unwrap_or("").to_string();
        let tag = if TAGS.contains(&tag.as_str()) { tag } else { String::new() };
        let notes = a["notes"].as_str().unwrap_or("").to_string();
        if !tag.is_empty() || !notes.is_empty() {
            out.tags.push((id.to_string(), TagInfo { tag, notes }));
        }
    }

    for l in v["loadouts"].as_array().into_iter().flatten() {
        let lo = if l["loadout"].is_object() { &l["loadout"] } else { l };
        let version = l["destinyVersion"].as_u64().or(lo["destinyVersion"].as_u64()).unwrap_or(2) as u8;
        let mut list = items(&lo["equipped"], true);
        list.extend(items(&lo["unequipped"], false));
        if list.is_empty() {
            continue;
        }
        out.loadouts.push(Loadout {
            id: 0,
            version,
            name: lo["name"].as_str().unwrap_or("DIM-Loadout").to_string(),
            class_type: lo["classType"].as_i64().unwrap_or(3),
            items: list,
            created: crate::db::now(),
        });
    }
    if out.tags.is_empty() && out.loadouts.is_empty() {
        return Err("Die Datei enthält keine Tags oder Loadouts.".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dim_export_wird_gelesen() {
        let text = r#"{
          "tags": [
            {"annotation": {"id": "111", "tag": "favorite", "notes": "Top"}},
            {"id": "222", "tag": "junk"},
            {"id": "333", "tag": "lovestorm"}
          ],
          "loadouts": [
            {"platformMembershipId": "1", "destinyVersion": 2, "loadout": {
              "name": "PvP", "classType": 1,
              "equipped": [{"id": "111", "hash": 5}],
              "unequipped": [{"id": "222", "hash": 6}]
            }}
          ]
        }"#;
        let d = parse(text).unwrap();
        assert_eq!(d.tags.len(), 2);
        assert_eq!(d.tags[0].1.notes, "Top");
        assert_eq!(d.loadouts[0].name, "PvP");
        assert_eq!(d.loadouts[0].class_type, 1);
        assert_eq!(d.loadouts[0].items.len(), 2);
        assert!(d.loadouts[0].items[0].equip);
        assert!(parse("kein json").is_err());
    }
}
