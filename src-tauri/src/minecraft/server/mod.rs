//! Eigene Minecraft-Server (Fabric, Forge, NeoForge): Anlegen, Starten, Konsole, Spieler,
//! server.properties, Welten, Backups, Mods, Erreichbarkeit (LAN/UPnP) und Auto-Start.

pub mod backup;
pub mod install;
pub mod net;
pub mod process;

use super::content::Target;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerDef {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    /// fabric | forge | neoforge
    pub loader: String,
    pub loader_version: String,
    pub ram_mb: u32,
    pub port: u16,
    pub installed: bool,
    /// Startbefehl nach der Installation (ohne Java und Speicher)
    pub launch: Vec<String>,
    pub java_component: String,
    pub color: String,
    pub origin: String,
    pub created: i64,
    pub last_started: i64,
    /// Automatisch starten, wenn ein Spieler beitreten will
    pub auto_start: bool,
    /// Leeren Server nach so vielen Minuten stoppen (0 = nie)
    pub auto_stop_minutes: u32,
    /// Automatische Backups alle x Minuten während der Server läuft (0 = aus)
    pub backup_minutes: u32,
    pub backup_keep: u32,
    /// Portfreigabe per UPnP beim Start versuchen
    pub upnp: bool,
}

impl Default for ServerDef {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            mc_version: String::new(),
            loader: "fabric".into(),
            loader_version: String::new(),
            ram_mb: 4096,
            port: 25565,
            installed: false,
            launch: vec![],
            java_component: String::new(),
            color: "#6fbf3f".into(),
            origin: String::new(),
            created: 0,
            last_started: 0,
            auto_start: false,
            auto_stop_minutes: 10,
            backup_minutes: 30,
            backup_keep: 10,
            upnp: false,
        }
    }
}

/// Laufzeitdaten eines gestarteten Servers.
pub struct SrvRun {
    pub pid: u32,
    pub stdin: Mutex<std::process::ChildStdin>,
    pub started: i64,
    pub ready: AtomicBool,
    pub players: Mutex<HashSet<String>>,
    pub stop: AtomicBool,
}

#[derive(Default)]
pub struct ServerState {
    pub running: Mutex<HashMap<String, Arc<SrvRun>>>,
    /// Auto-Start-Wächter je Server (true = soll weiterlaufen)
    pub listeners: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

pub fn base(root: &Path) -> PathBuf {
    root.join("servers")
}

pub fn path(root: &Path, id: &str) -> PathBuf {
    base(root).join(id)
}

/// Ordner mit den eigentlichen Serverdateien
pub fn dir(root: &Path, id: &str) -> PathBuf {
    path(root, id).join("server")
}

pub fn load(root: &Path, id: &str) -> Option<ServerDef> {
    if !super::instances::valid_id(id) {
        return None;
    }
    let mut d: ServerDef = serde_json::from_str(&std::fs::read_to_string(path(root, id).join("server.json")).ok()?).ok()?;
    d.id = id.into();
    Some(d)
}

pub fn save(root: &Path, d: &ServerDef) -> Result<(), String> {
    if !super::instances::valid_id(&d.id) {
        return Err("Ungültige Server-ID".into());
    }
    std::fs::create_dir_all(dir(root, &d.id)).map_err(|e| e.to_string())?;
    let f = path(root, &d.id).join("server.json");
    let tmp = f.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(d).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &f).map_err(|e| e.to_string())
}

pub fn list(root: &Path) -> Vec<ServerDef> {
    let mut v: Vec<ServerDef> = std::fs::read_dir(base(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| load(root, &e.file_name().to_string_lossy()))
        .collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}

pub fn unique_id(root: &Path, name: &str) -> String {
    let b = super::instances::slug(name);
    let mut id = b.clone();
    let mut n = 2;
    while path(root, &id).exists() {
        id = format!("{b}-{n}");
        n += 1;
    }
    id
}

pub fn target(root: &Path, id: &str) -> Result<Target, String> {
    let d = load(root, id).ok_or("Server nicht gefunden")?;
    Ok(Target {
        dir: dir(root, id),
        meta: path(root, id).join("content.json"),
        mc: d.mc_version,
        loader: d.loader,
        server: true,
    })
}

// ---------- server.properties ----------

/// Datei zeilenweise lesen; Reihenfolge und Kommentare bleiben beim Schreiben erhalten.
pub fn read_properties(file: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), unescape(v)))
        .collect()
}

fn unescape(v: &str) -> String {
    v.replace("\\:", ":").replace("\\=", "=").replace("\\\\", "\\")
}

fn escape(v: &str) -> String {
    v.replace('\\', "\\\\").replace(':', "\\:").replace('=', "\\=").replace(['\n', '\r'], " ")
}

/// Werte setzen: vorhandene Zeilen ersetzen, neue anhängen.
pub fn write_properties(file: &Path, changes: &BTreeMap<String, String>) -> Result<(), String> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut done: HashSet<&str> = HashSet::new();
    let mut out: Vec<String> = text
        .lines()
        .map(|l| {
            if let Some((k, _)) = l.split_once('=').filter(|_| !l.trim_start().starts_with('#')) {
                if let Some((key, v)) = changes.get_key_value(k.trim()) {
                    done.insert(key.as_str());
                    return format!("{key}={}", escape(v));
                }
            }
            l.to_string()
        })
        .collect();
    for (k, v) in changes {
        if !done.contains(k.as_str()) {
            out.push(format!("{k}={}", escape(v)));
        }
    }
    let valid_key = |k: &str| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_');
    if changes.keys().any(|k| !valid_key(k)) {
        return Err("Ungültiger Schlüssel".into());
    }
    std::fs::write(file, out.join("\n") + "\n").map_err(|e| e.to_string())
}

// ---------- Welten ----------

#[derive(Clone, Debug, Serialize)]
pub struct World {
    pub name: String,
    pub active: bool,
    pub size: u64,
    pub modified: i64,
}

fn dir_size(p: &Path) -> u64 {
    std::fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            _ => e.metadata().map(|m| m.len()).unwrap_or(0),
        })
        .sum()
}

pub fn level_name(root: &Path, id: &str) -> String {
    read_properties(&dir(root, id).join("server.properties")).get("level-name").cloned().filter(|s| !s.is_empty()).unwrap_or_else(|| "world".into())
}

pub fn worlds(root: &Path, id: &str) -> Vec<World> {
    let active = level_name(root, id);
    let d = dir(root, id);
    let mut v: Vec<World> = std::fs::read_dir(&d)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("level.dat").exists())
        .map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            World {
                active: name == active,
                size: dir_size(&e.path()),
                modified: e
                    .path()
                    .join("level.dat")
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0),
                name,
            }
        })
        .collect();
    v.sort_by(|a, b| b.active.cmp(&a.active).then(a.name.cmp(&b.name)));
    v
}

pub fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            copy_dir(&e.path(), &to)?;
        } else if e.file_name() != "session.lock" {
            std::fs::copy(e.path(), &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn valid_world_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 64 && !n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) && n != "." && n != ".."
}

// ---------- Spielerlisten (ops.json, whitelist.json, banned-players.json) ----------

pub fn player_list(root: &Path, id: &str, file: &str) -> Vec<String> {
    let v: serde_json::Value = std::fs::read_to_string(dir(root, id).join(file)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    v.as_array().into_iter().flatten().filter_map(|p| p["name"].as_str().map(str::to_string)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties() {
        let f = std::env::temp_dir().join(format!("ml-props-{}.properties", std::process::id()));
        std::fs::write(&f, "#Minecraft server properties\nmotd=A Minecraft Server\nmax-players=20\nlevel-seed=\n").unwrap();
        let mut c = BTreeMap::new();
        c.insert("max-players".to_string(), "8".to_string());
        c.insert("motd".to_string(), "Hallo: Welt".to_string());
        c.insert("white-list".to_string(), "true".to_string());
        write_properties(&f, &c).unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.starts_with("#Minecraft server properties\nmotd=Hallo\\: Welt\nmax-players=8\nlevel-seed=\n"));
        assert!(text.contains("white-list=true"));
        let p = read_properties(&f);
        assert_eq!(p["motd"], "Hallo: Welt");
        assert_eq!(p["max-players"], "8");
        let mut bad = BTreeMap::new();
        bad.insert("a\nb".to_string(), "x".to_string());
        assert!(write_properties(&f, &bad).is_err());
        let _ = std::fs::remove_file(f);
    }

    #[test]
    fn weltnamen() {
        assert!(valid_world_name("world"));
        assert!(!valid_world_name("../x"));
        assert!(!valid_world_name(""));
    }
}
