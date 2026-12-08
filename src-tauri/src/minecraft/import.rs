//! Import von Instanzen aus der CurseForge-App und der Modrinth App (wird kopiert,
//! die Originale bleiben unverändert).

use super::instances;
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub struct Importable {
    /// curseforge | modrinth
    pub source: String,
    pub name: String,
    pub path: String,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: String,
    pub mods: usize,
}

fn count_mods(dir: &Path) -> usize {
    std::fs::read_dir(dir.join("mods")).map(|d| d.flatten().count()).unwrap_or(0)
}

/// CurseForge `baseModLoader.name`: `forge-47.2.0`, `neoforge-21.1.77`, `fabric-0.15.3-1.20.1`
pub fn parse_cf_loader(name: &str) -> (String, String) {
    let (l, v) = super::modpacks::cf_loader(name);
    // Fabric hängt die Minecraft-Version an
    let v = if l == "fabric" || l == "quilt" { v.split('-').next().unwrap_or(&v).to_string() } else { v };
    (l, v)
}

fn curseforge() -> Vec<Importable> {
    let Some(home) = dirs::home_dir() else { return vec![] };
    let base = home.join("curseforge").join("minecraft").join("Instances");
    std::fs::read_dir(&base)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let dir = e.path();
            let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("minecraftinstance.json")).ok()?).ok()?;
            let (loader, lv) = v["baseModLoader"]["name"].as_str().map(parse_cf_loader).unwrap_or(("vanilla".into(), String::new()));
            Some(Importable {
                source: "curseforge".into(),
                name: v["name"].as_str().map(str::to_string).unwrap_or_else(|| e.file_name().to_string_lossy().to_string()),
                mc_version: v["gameVersion"].as_str().unwrap_or_default().into(),
                loader,
                loader_version: lv,
                mods: count_mods(&dir),
                path: dir.to_string_lossy().to_string(),
            })
        })
        .collect()
}

fn modrinth() -> Vec<Importable> {
    let Some(data) = dirs::data_dir() else { return vec![] };
    let mut out = vec![];
    for app in ["ModrinthApp", "com.modrinth.theseus"] {
        let base = data.join(app);
        let profiles = base.join("profiles");
        if !profiles.exists() {
            continue;
        }
        // Neuere Versionen: Metadaten in app.db (SQLite)
        let mut meta: std::collections::HashMap<String, (String, String, String, String)> = Default::default();
        if let Ok(c) = rusqlite::Connection::open_with_flags(base.join("app.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
            if let Ok(mut st) = c.prepare("SELECT path, name, game_version, mod_loader, IFNULL(mod_loader_version, '') FROM profiles") {
                let rows = st.query_map([], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?))
                });
                if let Ok(rows) = rows {
                    for (p, n, g, l, lv) in rows.flatten() {
                        meta.insert(p, (n, g, l, lv));
                    }
                }
            }
        }
        for e in std::fs::read_dir(&profiles).into_iter().flatten().flatten() {
            let dir = e.path();
            if !dir.is_dir() {
                continue;
            }
            let folder = e.file_name().to_string_lossy().to_string();
            let (name, mc, loader, lv) = if let Some(m) = meta.get(&folder) {
                m.clone()
            } else if let Some(v) = std::fs::read_to_string(dir.join("profile.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
                let m = &v["metadata"];
                (
                    m["name"].as_str().unwrap_or(&folder).to_string(),
                    m["game_version"].as_str().unwrap_or_default().to_string(),
                    m["loader"].as_str().unwrap_or("vanilla").to_string(),
                    m["loader_version"]["id"].as_str().unwrap_or_default().to_string(),
                )
            } else {
                continue;
            };
            out.push(Importable {
                source: "modrinth".into(),
                name,
                mc_version: mc,
                loader: if loader.is_empty() { "vanilla".into() } else { loader.to_lowercase() },
                loader_version: lv,
                mods: count_mods(&dir),
                path: dir.to_string_lossy().to_string(),
            });
        }
    }
    out
}

pub fn list() -> Vec<Importable> {
    let mut v = curseforge();
    v.extend(modrinth());
    v.retain(|i| !i.mc_version.is_empty());
    v
}

/// Dateien, die zum fremden Launcher gehören und nicht mitkopiert werden
const SKIP: &[&str] = &["minecraftinstance.json", "profile.json", ".curseclient", "logs", "crash-reports", ".fabric", ".mixin.out"];

fn collect_files(src: &Path, rel: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(src.join(rel)).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if rel.as_os_str().is_empty() && SKIP.contains(&name.as_str()) {
            continue;
        }
        let r = rel.join(&name);
        match e.file_type() {
            Ok(t) if t.is_dir() => collect_files(src, &r, out),
            Ok(t) if t.is_file() => out.push(r),
            _ => {}
        }
    }
}

/// Instanz kopieren. `report(fertig, gesamt)`.
pub fn import(root: &Path, item: &Importable, ram_mb: u32, report: &dyn Fn(usize, usize)) -> Result<instances::Instance, String> {
    let src = PathBuf::from(&item.path);
    // Nur aus den bekannten Launcher-Ordnern importieren
    let allowed = list().into_iter().any(|i| i.path == item.path);
    if !allowed || !src.is_dir() {
        return Err("Unbekannter Quellordner".into());
    }
    let inst = instances::Instance {
        id: instances::unique_id(root, &item.name),
        name: item.name.clone(),
        mc_version: item.mc_version.clone(),
        loader: if super::loaders::LOADERS.contains(&item.loader.as_str()) { item.loader.clone() } else { "vanilla".into() },
        loader_version: item.loader_version.clone(),
        ram_mb: ram_mb.max(4096),
        color: if item.source == "curseforge" { "#f48a52".into() } else { "#5ee08c".into() },
        created: chrono::Utc::now().timestamp(),
        origin: format!("import:{}", item.source),
        ..Default::default()
    };
    instances::save(root, &inst)?;
    let dest = instances::game_dir(root, &inst.id);
    let mut files = vec![];
    collect_files(&src, Path::new(""), &mut files);
    let total = files.len();
    for (i, rel) in files.iter().enumerate() {
        let to = dest.join(rel);
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::copy(src.join(rel), &to).map_err(|e| format!("{}: {e}", rel.display()))?;
        if i % 25 == 0 || i + 1 == total {
            report(i + 1, total);
        }
    }
    Ok(inst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cf_loader() {
        assert_eq!(parse_cf_loader("forge-47.2.0"), ("forge".into(), "47.2.0".into()));
        assert_eq!(parse_cf_loader("fabric-0.15.3-1.20.1"), ("fabric".into(), "0.15.3".into()));
        assert_eq!(parse_cf_loader("neoforge-21.1.77"), ("neoforge".into(), "21.1.77".into()));
    }
}
