//! Bungie-Manifest (Spieldaten: Namen, Icons, Perks …).
//! Es wird die SQLite-Fassung („mobile world content“) geladen und Definitionen werden
//! einzeln per Hash abgefragt – so bleibt der Arbeitsspeicher klein.

use super::{api, DestinyState};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

pub struct Manifest {
    conn: Mutex<Connection>,
    cache: Mutex<HashMap<(&'static str, u32), Option<Arc<Value>>>>,
    #[allow(dead_code)]
    pub version: String,
    pub lang: String,
}

/// Höchstzahl zwischengespeicherter (gekürzter) Definitionen
const CACHE_MAX: usize = 20_000;

/// Felder, die pro Tabelle behalten werden (alles andere wird verworfen)
fn keep_fields(table: &str) -> &'static [&'static str] {
    match table {
        "DestinyInventoryItemDefinition" => &[
            "displayProperties", "itemType", "itemSubType", "itemTypeDisplayName", "inventory", "classType",
            "equippable", "nonTransferrable", "collectibleHash", "iconWatermark", "redacted", "plug",
            // Destiny 1
            "itemName", "icon", "tierType", "bucketTypeHash", "itemTypeName",
        ],
        "DestinyStatDefinition" => &["displayProperties", "statName"],
        "DestinyInventoryBucketDefinition" => &["displayProperties", "bucketName", "bucketOrder"],
        "DestinyObjectiveDefinition" => &["progressDescription"],
        "DestinyProgressionDefinition" => &["displayProperties", "rankIcon", "steps"],
        "DestinySeasonDefinition" => &["displayProperties", "seasonPassHash", "seasonPassList"],
        "DestinySeasonPassDefinition" => &["rewardProgressionHash", "prestigeProgressionHash"],
        _ => &["displayProperties"],
    }
}

/// Kürzt eine Definition auf die benötigten Felder.
pub fn trim(table: &str, full: Value) -> Value {
    let Value::Object(mut map) = full else { return full };
    let mut out = serde_json::Map::new();
    for k in keep_fields(table) {
        if let Some(mut v) = map.remove(*k) {
            match *k {
                "displayProperties" => {
                    if let Value::Object(dp) = &mut v {
                        dp.retain(|key, _| matches!(key.as_str(), "name" | "description" | "icon" | "smallTransparentIcon" | "subtitle"));
                    }
                }
                "inventory" => {
                    if let Value::Object(inv) = &mut v {
                        inv.retain(|key, _| matches!(key.as_str(), "bucketTypeHash" | "tierType"));
                    }
                }
                "plug" => {
                    if let Value::Object(pl) = &mut v {
                        pl.retain(|key, _| key == "plugCategoryIdentifier");
                    }
                }
                "steps" => {
                    if let Value::Array(steps) = &mut v {
                        for st in steps.iter_mut() {
                            if let Value::Object(o) = st {
                                o.retain(|key, _| key == "stepName");
                            }
                        }
                    }
                }
                _ => {}
            }
            out.insert(k.to_string(), v);
        }
    }
    Value::Object(out)
}

/// Hash → Zeilen-ID der Manifest-Tabelle (vorzeichenbehaftete 32-Bit-Zahl)
pub fn row_id(hash: u32) -> i64 {
    hash as i32 as i64
}

impl Manifest {
    pub fn open(path: &std::path::Path, version: String, lang: String) -> Result<Self, String> {
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| e.to_string())?;
        // Kleiner Seiten-Cache (Standard wäre größer) – Abfragen per Primärschlüssel sind ohnehin schnell
        let _ = conn.execute_batch("PRAGMA cache_size = -2000;");
        Ok(Self { conn: Mutex::new(conn), cache: Mutex::new(HashMap::new()), version, lang })
    }

    /// Definition aus einer Tabelle, z. B. ("DestinyInventoryItemDefinition", hash).
    /// Es werden nur die Felder behalten, die die App liest – das spart viel Arbeitsspeicher.
    pub fn def(&self, table: &'static str, hash: u32) -> Option<Arc<Value>> {
        if let Some(v) = self.cache.lock().unwrap().get(&(table, hash)) {
            return v.clone();
        }
        let json: Option<String> = {
            let c = self.conn.lock().unwrap();
            c.query_row(&format!("SELECT json FROM {table} WHERE id = ?1"), params![row_id(hash)], |r| r.get(0))
                .optional()
                .ok()
                .flatten()
        };
        let v = json
            .and_then(|j| serde_json::from_str::<Value>(&j).ok())
            .map(|full| Arc::new(trim(table, full)));
        let mut cache = self.cache.lock().unwrap();
        if cache.len() >= CACHE_MAX {
            cache.clear();
        }
        cache.insert((table, hash), v.clone());
        v
    }

    pub fn item(&self, hash: u32) -> Option<Arc<Value>> {
        self.def("DestinyInventoryItemDefinition", hash)
    }
}

fn dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("MultiLink").join("manifest")
}

/// Stellt sicher, dass das Manifest in der gewünschten Sprache aktuell ist.
pub async fn ensure(app: &AppHandle, http: &reqwest::Client, st: &DestinyState, lang: &str, d1: bool) -> Result<Arc<Manifest>, String> {
    let _guard = st.manifest_lock.lock().await;
    let lang = if lang == "en" { "en" } else { "de" };
    if let Some(m) = st.manifest(d1) {
        if m.lang == lang {
            return Ok(m);
        }
    }
    let url = if d1 { "https://www.bungie.net/d1/Platform/Destiny/Manifest/" } else { "https://www.bungie.net/Platform/Destiny2/Manifest/" };
    let info = api::get_public(http, url).await?;
    let version = info["version"].as_str().unwrap_or_default().to_string();
    let path_rel = info["mobileWorldContentPaths"][lang]
        .as_str()
        .or_else(|| info["mobileWorldContentPaths"]["en"].as_str())
        .ok_or("Manifest-Pfad fehlt")?
        .to_string();

    let tag = if d1 { "d1" } else { "d2" };
    let dir = dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let db_path = dir.join(format!("{tag}_{lang}.sqlite"));
    let ver_path = dir.join(format!("{tag}_{lang}.version"));
    let current = std::fs::read_to_string(&ver_path).unwrap_or_default();

    if current.trim() != version || !db_path.exists() {
        let _ = app.emit("destiny-manifest", serde_json::json!({"state": "download", "d1": d1}));
        let bytes = http
            .get(api::icon(&path_rel))
            .send()
            .await
            .map_err(|e| e.to_string())?
            .bytes()
            .await
            .map_err(|e| e.to_string())?;
        let _ = app.emit("destiny-manifest", serde_json::json!({"state": "unpack", "d1": d1}));
        let tmp = dir.join(format!("{tag}_{lang}.tmp"));
        let tmp2 = tmp.clone();
        tauri::async_runtime::spawn_blocking(move || unzip_first(&bytes, &tmp2))
            .await
            .map_err(|e| e.to_string())??;
        // Alte Verbindung freigeben, dann ersetzen
        if d1 { *st.manifest_d1.write().unwrap() = None; } else { *st.manifest_d2.write().unwrap() = None; }
        let _ = std::fs::remove_file(&db_path);
        std::fs::rename(&tmp, &db_path).map_err(|e| e.to_string())?;
        std::fs::write(&ver_path, &version).map_err(|e| e.to_string())?;
    }
    let m = Arc::new(Manifest::open(&db_path, version, lang.to_string())?);
    if d1 { *st.manifest_d1.write().unwrap() = Some(m.clone()); } else { *st.manifest_d2.write().unwrap() = Some(m.clone()); }
    let _ = app.emit("destiny-manifest", serde_json::json!({"state": "ready", "d1": d1}));
    Ok(m)
}

fn unzip_first(bytes: &[u8], out: &std::path::Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut file = zip.by_index(0).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(file.size() as usize);
    file.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    std::fs::write(out, buf).map_err(|e| e.to_string())
}

/// Test-Manifest im Speicher (für Unit-Tests anderer Module)
#[cfg(test)]
pub fn test_manifest(defs: &[(&str, u32, Value)]) -> Manifest {
    let c = Connection::open_in_memory().unwrap();
    for t in ["DestinyInventoryItemDefinition", "DestinyStatDefinition", "DestinyInventoryBucketDefinition", "DestinyObjectiveDefinition"] {
        c.execute(&format!("CREATE TABLE {t} (id INTEGER PRIMARY KEY, json TEXT)"), []).unwrap();
    }
    for (t, h, v) in defs {
        c.execute(&format!("INSERT INTO {t}(id,json) VALUES(?1,?2)"), params![row_id(*h), v.to_string()]).unwrap();
    }
    Manifest { conn: Mutex::new(c), cache: Mutex::new(HashMap::new()), version: "test".into(), lang: "de".into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn definitionen_werden_gekuerzt() {
        let full = json!({
            "displayProperties": {"name": "Ace", "icon": "/a.png", "highResIcon": "/big.png", "iconSequences": [1, 2, 3]},
            "itemType": 3, "inventory": {"bucketTypeHash": 1, "tierType": 6, "stackUniqueLabel": "x"},
            "sockets": {"socketEntries": [1, 2, 3]}, "stats": {"stats": {}}, "investmentStats": [1], "screenshot": "/s.jpg"
        });
        let t = trim("DestinyInventoryItemDefinition", full);
        assert_eq!(t["displayProperties"]["name"], "Ace");
        assert!(t["displayProperties"]["highResIcon"].is_null());
        assert_eq!(t["inventory"]["tierType"], 6);
        assert!(t["inventory"]["stackUniqueLabel"].is_null());
        assert!(t["sockets"].is_null() && t["stats"].is_null() && t["screenshot"].is_null());
        assert_eq!(t["itemType"], 3);
    }

    #[test]
    fn hash_wird_als_vorzeichenbehaftete_id_gesucht() {
        assert_eq!(row_id(3448274439), -846692857);
        let m = test_manifest(&[("DestinyInventoryItemDefinition", 3448274439, json!({"displayProperties": {"name": "Helm"}}))]);
        assert_eq!(m.item(3448274439).unwrap()["displayProperties"]["name"], "Helm");
        assert!(m.item(1).is_none());
    }
}
