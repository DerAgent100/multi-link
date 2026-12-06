//! Tags, Notizen und Loadouts in der lokalen SQLite-Datenbank.

use super::actions::LoadoutItem;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct TagInfo {
    pub tag: String,
    pub notes: String,
}

pub const TAGS: &[&str] = &["favorite", "keep", "infuse", "junk", "archive"];

pub fn tags_all(c: &Connection) -> HashMap<String, TagInfo> {
    let mut stmt = match c.prepare("SELECT item_id, tag, notes FROM d_tags") {
        Ok(s) => s,
        Err(_) => return HashMap::new(),
    };
    stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, TagInfo { tag: r.get(1)?, notes: r.get(2)? })))
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
}

pub fn tag_set(c: &Connection, item_id: &str, info: &TagInfo) -> rusqlite::Result<()> {
    let tag = if TAGS.contains(&info.tag.as_str()) { info.tag.as_str() } else { "" };
    if tag.is_empty() && info.notes.trim().is_empty() {
        c.execute("DELETE FROM d_tags WHERE item_id=?1", params![item_id])?;
    } else {
        c.execute(
            "INSERT INTO d_tags(item_id,tag,notes) VALUES(?1,?2,?3)
             ON CONFLICT(item_id) DO UPDATE SET tag=excluded.tag, notes=excluded.notes",
            params![item_id, tag, info.notes.trim()],
        )?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Loadout {
    pub id: i64,
    pub version: u8,
    pub name: String,
    /// 0 Titan, 1 Jäger, 2 Warlock, 3 alle
    pub class_type: i64,
    pub items: Vec<LoadoutItem>,
    pub created: i64,
}

pub fn loadouts_all(c: &Connection, version: u8) -> Vec<Loadout> {
    let mut stmt = match c.prepare("SELECT id, version, name, class_type, items, created FROM d_loadouts WHERE version=?1 ORDER BY name COLLATE NOCASE") {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    stmt.query_map(params![version], |r| {
        Ok(Loadout {
            id: r.get(0)?,
            version: r.get::<_, i64>(1)? as u8,
            name: r.get(2)?,
            class_type: r.get(3)?,
            items: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
            created: r.get(5)?,
        })
    })
    .map(|rows| rows.flatten().collect())
    .unwrap_or_default()
}

pub fn loadout_save(c: &Connection, l: &Loadout) -> rusqlite::Result<i64> {
    let items = serde_json::to_string(&l.items).unwrap_or_else(|_| "[]".into());
    let version = if l.version == 1 { 1 } else { 2 };
    if l.id > 0 {
        c.execute(
            "UPDATE d_loadouts SET name=?2, class_type=?3, items=?4, version=?5 WHERE id=?1",
            params![l.id, l.name.trim(), l.class_type, items, version],
        )?;
        Ok(l.id)
    } else {
        c.execute(
            "INSERT INTO d_loadouts(version,name,class_type,items,created) VALUES(?1,?2,?3,?4,?5)",
            params![version, l.name.trim(), l.class_type, items, crate::db::now()],
        )?;
        Ok(c.last_insert_rowid())
    }
}

pub fn loadout_delete(c: &Connection, id: i64) -> rusqlite::Result<()> {
    c.execute("DELETE FROM d_loadouts WHERE id=?1", params![id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(crate::db::SCHEMA).unwrap();
        c
    }

    #[test]
    fn tags_speichern_und_loeschen() {
        let c = mem();
        tag_set(&c, "i1", &TagInfo { tag: "favorite".into(), notes: "PvP".into() }).unwrap();
        tag_set(&c, "i2", &TagInfo { tag: "ungültig".into(), notes: "".into() }).unwrap();
        let t = tags_all(&c);
        assert_eq!(t["i1"].tag, "favorite");
        assert!(!t.contains_key("i2"));
        tag_set(&c, "i1", &TagInfo::default()).unwrap();
        assert!(tags_all(&c).is_empty());
    }

    #[test]
    fn loadouts_crud() {
        let c = mem();
        let id = loadout_save(&c, &Loadout { version: 2, name: "Raid".into(), class_type: 0, items: vec![LoadoutItem { id: "a".into(), hash: 1, equip: true }], ..Default::default() }).unwrap();
        let all = loadouts_all(&c, 2);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].items[0].id, "a");
        assert!(loadouts_all(&c, 1).is_empty());
        loadout_delete(&c, id).unwrap();
        assert!(loadouts_all(&c, 2).is_empty());
    }
}
