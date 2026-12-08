//! Modpacks: Modrinth (.mrpack) und CurseForge (ZIP mit manifest.json) als neue Instanz
//! installieren; Modrinth-Packs auch als Server-Dateien entpacken.

use super::content::Manual;
use super::download::{self, Dl};
use super::{curseforge, instances, modrinth};
use serde_json::Value;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Rückmeldung: (fertig, gesamt, Text)
pub type Report<'a> = &'a (dyn Fn(usize, usize, &str) + Send + Sync);

/// Relativer Pfad ohne `..`, ohne Laufwerk – sonst None.
pub fn safe_rel(p: &str) -> Option<PathBuf> {
    let path = Path::new(p);
    if path.is_absolute() || p.contains(':') {
        return None;
    }
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Normal(x) => out.push(x),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn read_zip_json(zip: &Path, name: &str) -> Result<Value, String> {
    let f = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Modpack beschädigt: {e}"))?;
    let mut e = z.by_name(name).map_err(|_| format!("{name} fehlt im Modpack"))?;
    let mut s = String::new();
    e.read_to_string(&mut s).map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

/// Alle Einträge unter `prefix/` nach `dest` entpacken. Liefert die Anzahl Dateien.
pub fn extract_prefix(zip: &Path, prefix: &str, dest: &Path) -> Result<usize, String> {
    let f = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let pre = format!("{}/", prefix.trim_end_matches('/'));
    let mut n = 0;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().replace('\\', "/");
        let Some(rel) = name.strip_prefix(&pre) else { continue };
        if rel.is_empty() || e.is_dir() {
            continue;
        }
        let Some(rel) = safe_rel(rel) else { continue };
        let out = dest.join(rel);
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut buf = vec![];
        e.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        std::fs::write(&out, buf).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

/// Loader aus den Abhängigkeiten eines .mrpack.
pub fn mrpack_loader(deps: &Value) -> (String, String, String) {
    let mc = deps["minecraft"].as_str().unwrap_or_default().to_string();
    for (k, l) in [("fabric-loader", "fabric"), ("quilt-loader", "quilt"), ("neoforge", "neoforge"), ("forge", "forge")] {
        if let Some(v) = deps[k].as_str() {
            return (mc, l.into(), v.into());
        }
    }
    (mc, "vanilla".into(), String::new())
}

/// Loader aus CurseForge `modLoaders[].id`, z. B. `forge-47.2.0`, `neoforge-21.1.77`, `fabric-0.16.9`.
pub fn cf_loader(id: &str) -> (String, String) {
    for l in ["neoforge", "forge", "fabric", "quilt"] {
        if let Some(v) = id.strip_prefix(&format!("{l}-")) {
            // NeoForge 1.20.1 hieß "neoforge-1.20.1-47.1.x" – Minecraft-Präfix abschneiden
            let v = v.rsplit_once('-').filter(|(a, _)| a.starts_with("1.")).map(|(_, b)| b).unwrap_or(v);
            return (l.into(), v.into());
        }
    }
    ("vanilla".into(), String::new())
}

/// .mrpack laden: (Pfad zur Datei, Projekt-Titel, Versionsname)
pub async fn fetch_mrpack(http: &reqwest::Client, root: &Path, project: &str, version: &str) -> Result<(PathBuf, String, String, String), String> {
    let list = modrinth::versions(http, project, &[], "").await?;
    let v = if version.is_empty() { list.first() } else { list.iter().find(|v| v.version_id == version) }
        .cloned()
        .ok_or("Modpack-Version nicht gefunden")?;
    let f = v.main_file().cloned().ok_or("Modpack ohne Datei")?;
    let path = root.join("cache").join("packs").join(&f.filename);
    download::fetch_all(http, vec![Dl { url: f.url, path: path.clone(), sha1: f.sha1, size: f.size }], |_, _| {}).await?;
    let info = modrinth::project(http, project).await.unwrap_or_default();
    let title = info["title"].as_str().unwrap_or(&f.filename).to_string();
    let icon = info["icon_url"].as_str().unwrap_or_default().to_string();
    Ok((path, title, v.version_id, icon))
}

/// Dateien eines .mrpack in `dest` laden und Overrides entpacken. `side`: client | server
pub async fn apply_mrpack(http: &reqwest::Client, zip: &Path, dest: &Path, side: &str, report: Report<'_>) -> Result<(), String> {
    let index = read_zip_json(zip, "modrinth.index.json")?;
    let mut dls = vec![];
    for f in index["files"].as_array().into_iter().flatten() {
        if f["env"][side].as_str() == Some("unsupported") {
            continue;
        }
        let Some(rel) = f["path"].as_str().and_then(safe_rel) else { continue };
        let Some(url) = f["downloads"][0].as_str() else { continue };
        dls.push(Dl { url: url.into(), path: dest.join(rel), sha1: f["hashes"]["sha1"].as_str().map(str::to_string), size: f["fileSize"].as_u64() });
    }
    download::fetch_all(http, dls, |d, t| report(d, t, "Dateien")).await?;
    extract_prefix(zip, "overrides", dest)?;
    extract_prefix(zip, if side == "server" { "server-overrides" } else { "client-overrides" }, dest)?;
    Ok(())
}

/// Modrinth-Modpack als neue Instanz anlegen (ohne Spieldateien; die lädt `prepare`).
pub async fn install_modrinth(
    http: &reqwest::Client,
    root: &Path,
    project: &str,
    version: &str,
    ram_mb: u32,
    report: Report<'_>,
) -> Result<instances::Instance, String> {
    report(0, 1, "Modpack");
    let (zip, title, vid, _) = fetch_mrpack(http, root, project, version).await?;
    let index = read_zip_json(&zip, "modrinth.index.json")?;
    let (mc, loader, lv) = mrpack_loader(&index["dependencies"]);
    if mc.is_empty() {
        return Err("Modpack ohne Minecraft-Version".into());
    }
    let inst = instances::Instance {
        id: instances::unique_id(root, &title),
        name: title,
        mc_version: mc,
        loader,
        loader_version: lv,
        ram_mb: ram_mb.max(4096),
        color: "#d9783e".into(),
        created: chrono::Utc::now().timestamp(),
        origin: format!("modrinth:{project}:{vid}"),
        ..Default::default()
    };
    instances::save(root, &inst)?;
    apply_mrpack(http, &zip, &instances::game_dir(root, &inst.id), "client", report).await?;
    Ok(inst)
}

/// CurseForge-Modpack als neue Instanz. Liefert die Instanz und Dateien zum Selbst-Laden.
pub async fn install_curseforge(
    http: &reqwest::Client,
    key: &str,
    root: &Path,
    project: &str,
    file: &str,
    ram_mb: u32,
    report: Report<'_>,
) -> Result<(instances::Instance, Vec<Manual>), String> {
    report(0, 1, "Modpack");
    let list = curseforge::files(http, key, project, "", "").await?;
    let v = if file.is_empty() { list.first() } else { list.iter().find(|v| v.version_id == file) }
        .cloned()
        .ok_or("Modpack-Datei nicht gefunden")?;
    let f = v.main_file().cloned().ok_or("Modpack ohne Datei")?;
    let info = curseforge::mods_by_id(http, key, &[project.parse().unwrap_or(0)]).await.unwrap_or_default();
    let (title, page) = info.first().map(|h| (h.title.clone(), h.url.clone())).unwrap_or((f.filename.clone(), String::new()));
    if f.url.is_empty() {
        return Err(format!("Der Autor erlaubt keinen Download über andere Programme. Bitte auf {page} selbst laden."));
    }
    let zip = root.join("cache").join("packs").join(&f.filename);
    download::fetch_all(http, vec![Dl { url: f.url, path: zip.clone(), sha1: f.sha1, size: f.size }], |_, _| {}).await?;
    let manifest = read_zip_json(&zip, "manifest.json")?;
    let mc = manifest["minecraft"]["version"].as_str().unwrap_or_default().to_string();
    let lid = manifest["minecraft"]["modLoaders"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|l| l["primary"].as_bool() == Some(true))
        .or_else(|| manifest["minecraft"]["modLoaders"].get(0))
        .and_then(|l| l["id"].as_str())
        .unwrap_or_default()
        .to_string();
    let (loader, lv) = cf_loader(&lid);
    let inst = instances::Instance {
        id: instances::unique_id(root, &title),
        name: title,
        mc_version: mc,
        loader,
        loader_version: lv,
        ram_mb: ram_mb.max(6144),
        color: "#f48a52".into(),
        created: chrono::Utc::now().timestamp(),
        origin: format!("curseforge:{project}:{}", v.version_id),
        ..Default::default()
    };
    instances::save(root, &inst)?;
    let game = instances::game_dir(root, &inst.id);

    let wanted: Vec<(u64, u64)> = manifest["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| Some((x["projectID"].as_u64()?, x["fileID"].as_u64()?)))
        .collect();
    let files = curseforge::files_by_id(http, key, &wanted.iter().map(|w| w.1).collect::<Vec<_>>()).await?;
    let classes = curseforge::classes(http, key, &wanted.iter().map(|w| w.0).collect::<Vec<_>>()).await.unwrap_or_default();
    let mut dls = vec![];
    let mut missing: Vec<(u64, String)> = vec![];
    for fv in &files {
        let pid: u64 = fv.project_id.parse().unwrap_or(0);
        let Some(mf) = fv.main_file() else { continue };
        if mf.filename.contains(['/', '\\']) || mf.filename.contains("..") {
            continue;
        }
        let sub = match classes.get(&pid) {
            Some(12) => "resourcepacks",
            Some(6552) => "shaderpacks",
            _ => "mods",
        };
        if mf.url.is_empty() {
            missing.push((pid, mf.filename.clone()));
        } else {
            dls.push(Dl { url: mf.url.clone(), path: game.join(sub).join(&mf.filename), sha1: mf.sha1.clone(), size: mf.size });
        }
    }
    download::fetch_all(http, dls, |d, t| report(d, t, "Dateien")).await?;
    let overrides = manifest["overrides"].as_str().unwrap_or("overrides");
    extract_prefix(&zip, overrides, &game)?;

    let mut manual = vec![];
    if !missing.is_empty() {
        let infos = curseforge::mods_by_id(http, key, &missing.iter().map(|m| m.0).collect::<Vec<_>>()).await.unwrap_or_default();
        for (pid, filename) in missing {
            let h = infos.iter().find(|h| h.id == pid.to_string());
            manual.push(Manual {
                title: h.map(|h| h.title.clone()).unwrap_or_else(|| format!("#{pid}")),
                url: h.map(|h| format!("{}/files", h.url)).unwrap_or_else(|| format!("https://www.curseforge.com/projects/{pid}")),
                filename,
            });
        }
        let _ = std::fs::write(instances::path(root, &inst.id).join("manual.json"), serde_json::to_string_pretty(&manual).unwrap());
    }
    Ok((inst, manual))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pfade() {
        assert_eq!(safe_rel("mods/a.jar").unwrap(), PathBuf::from("mods").join("a.jar"));
        assert!(safe_rel("../x").is_none());
        assert!(safe_rel("C:/x").is_none());
        assert!(safe_rel("/etc/x").is_none());
        assert!(safe_rel("mods/../../x").is_none());
    }

    #[test]
    fn loader_erkennen() {
        assert_eq!(mrpack_loader(&json!({"minecraft":"1.21.1","neoforge":"21.1.77"})), ("1.21.1".into(), "neoforge".into(), "21.1.77".into()));
        assert_eq!(mrpack_loader(&json!({"minecraft":"1.20.1","fabric-loader":"0.15.0"})).1, "fabric");
        assert_eq!(cf_loader("forge-47.2.0"), ("forge".into(), "47.2.0".into()));
        assert_eq!(cf_loader("neoforge-21.1.77"), ("neoforge".into(), "21.1.77".into()));
        assert_eq!(cf_loader("fabric-0.16.9"), ("fabric".into(), "0.16.9".into()));
        assert_eq!(cf_loader("neoforge-1.20.1-47.1.106"), ("neoforge".into(), "47.1.106".into()));
    }

    /// Manuell (Internet): echtes Modrinth-Modpack als Instanz anlegen
    #[test]
    #[ignore]
    fn echtes_modpack() {
        let root = std::env::temp_dir().join("ml-pack-test");
        let http = reqwest::Client::builder().user_agent("MultiLink-Test").build().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let rep = |d: usize, t: usize, m: &str| if d == t { println!("{m} {d}/{t}") };
        let inst = rt.block_on(install_modrinth(&http, &root, "fabulously-optimized", "", 4096, &rep)).unwrap();
        println!("{inst:?}");
        assert!(instances::game_dir(&root, &inst.id).join("mods").read_dir().unwrap().count() > 3);
    }
}
