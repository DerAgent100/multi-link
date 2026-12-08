//! Instanzen: eigener Spielordner pro Instanz (Mods, Welten, Einstellungen),
//! gemeinsame Versionen/Bibliotheken/Assets/Java im Wurzelordner.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    /// vanilla | fabric | quilt | forge | neoforge
    pub loader: String,
    pub loader_version: String,
    /// Versions-ID nach der Installation (z. B. `fabric-loader-0.16.9-1.21.4`)
    pub version_id: String,
    pub installed: bool,
    pub ram_mb: u32,
    pub java_args: String,
    pub color: String,
    pub created: i64,
    pub last_played: i64,
    pub playtime_secs: i64,
    /// Woher die Instanz stammt (z. B. Modpack-Name), nur zur Anzeige
    pub origin: String,
}

pub fn dir(root: &Path) -> PathBuf {
    root.join("instances")
}

pub fn path(root: &Path, id: &str) -> PathBuf {
    dir(root).join(id)
}

pub fn game_dir(root: &Path, id: &str) -> PathBuf {
    path(root, id).join("minecraft")
}

fn file(root: &Path, id: &str) -> PathBuf {
    path(root, id).join("instance.json")
}

/// Nur Buchstaben, Ziffern und Bindestriche – sicher als Ordnername.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn slug(name: &str) -> String {
    let mut s: String = name
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ä' => 'a',
            'ö' => 'o',
            'ü' => 'u',
            'ß' => 's',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        })
        .collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let s = s.trim_matches('-').chars().take(40).collect::<String>();
    if s.is_empty() { "instanz".into() } else { s }
}

pub fn unique_id(root: &Path, name: &str) -> String {
    let base = slug(name);
    let mut id = base.clone();
    let mut n = 2;
    while path(root, &id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

pub fn list(root: &Path) -> Vec<Instance> {
    let mut out: Vec<Instance> = std::fs::read_dir(dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().to_string();
            load(root, &id)
        })
        .collect();
    out.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

pub fn load(root: &Path, id: &str) -> Option<Instance> {
    if !valid_id(id) {
        return None;
    }
    let mut i: Instance = serde_json::from_str(&std::fs::read_to_string(file(root, id)).ok()?).ok()?;
    i.id = id.to_string();
    Some(i)
}

pub fn save(root: &Path, inst: &Instance) -> Result<(), String> {
    if !valid_id(&inst.id) {
        return Err("Ungültige Instanz-ID".into());
    }
    std::fs::create_dir_all(game_dir(root, &inst.id)).map_err(|e| e.to_string())?;
    let tmp = file(root, &inst.id).with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(inst).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file(root, &inst.id)).map_err(|e| e.to_string())
}

/// Inhalte einer Instanz (Mods, Ressourcenpakete, Shader, Welten).
#[derive(Clone, Debug, Serialize)]
pub struct ContentFile {
    pub file: String,
    pub name: String,
    pub enabled: bool,
    pub size: u64,
    pub modified: i64,
    pub is_dir: bool,
    /// Herkunft (falls über Multi Link installiert oder erkannt)
    pub title: String,
    pub icon: String,
    pub source: String,
    pub version: String,
}

pub fn content_dir(kind: &str) -> Option<&'static str> {
    match kind {
        "mods" => Some("mods"),
        "resourcepacks" => Some("resourcepacks"),
        "shaderpacks" => Some("shaderpacks"),
        "saves" => Some("saves"),
        _ => None,
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn content(root: &Path, id: &str, kind: &str) -> Vec<ContentFile> {
    content_in(&game_dir(root, id), kind)
}

/// Inhalte eines beliebigen Spiel- oder Serverordners.
pub fn content_in(base: &Path, kind: &str) -> Vec<ContentFile> {
    let Some(sub) = content_dir(kind) else { return vec![] };
    let mut out: Vec<ContentFile> = std::fs::read_dir(base.join(sub))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().to_string();
            let meta = e.metadata().ok()?;
            let enabled = !file.ends_with(".disabled");
            let base = file.trim_end_matches(".disabled");
            if kind == "mods" && !base.ends_with(".jar") {
                return None;
            }
            let name = base.trim_end_matches(".jar").trim_end_matches(".zip").to_string();
            Some(ContentFile {
                name,
                enabled,
                size: if meta.is_dir() { 0 } else { meta.len() },
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0),
                is_dir: meta.is_dir(),
                file,
                title: String::new(),
                icon: String::new(),
                source: String::new(),
                version: String::new(),
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Mod/Pack an- oder ausschalten (Endung `.disabled`).
#[cfg_attr(not(test), allow(dead_code))]
pub fn toggle(root: &Path, id: &str, kind: &str, file: &str, enabled: bool) -> Result<String, String> {
    toggle_in(&game_dir(root, id), kind, file, enabled)
}

pub fn toggle_in(base: &Path, kind: &str, file: &str, enabled: bool) -> Result<String, String> {
    let sub = content_dir(kind).ok_or("Unbekannte Art")?;
    if file.contains(['/', '\\']) || file.contains("..") {
        return Err("Ungültiger Dateiname".into());
    }
    let dir = base.join(sub);
    let base = file.trim_end_matches(".disabled");
    let target = if enabled { base.to_string() } else { format!("{base}.disabled") };
    if target != file {
        std::fs::rename(dir.join(file), dir.join(&target)).map_err(|e| e.to_string())?;
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        assert_eq!(slug("Better MC [Fabric]"), "better-mc-fabric");
        assert_eq!(slug("Größe & Über"), "grose-uber");
        assert_eq!(slug("   "), "instanz");
        assert!(valid_id("better-mc-2"));
        assert!(!valid_id("../x"));
        assert!(!valid_id(""));
    }

    #[test]
    fn schalten() {
        let root = std::env::temp_dir().join(format!("ml-mc-test-{}", std::process::id()));
        let mods = game_dir(&root, "t").join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("sodium.jar"), b"x").unwrap();
        std::fs::write(mods.join("readme.txt"), b"x").unwrap();
        assert_eq!(content(&root, "t", "mods").len(), 1);
        let f = toggle(&root, "t", "mods", "sodium.jar", false).unwrap();
        assert_eq!(f, "sodium.jar.disabled");
        let c = content(&root, "t", "mods");
        assert!(!c[0].enabled);
        assert_eq!(c[0].name, "sodium");
        assert!(toggle(&root, "t", "mods", "../x.jar", true).is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
