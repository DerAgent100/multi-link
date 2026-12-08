//! Inhalte (Mods, Ressourcenpakete, Shader) aus Modrinth und CurseForge: gemeinsame Typen,
//! Suche über beide Quellen, Installieren mit Abhängigkeiten, Updates, Herkunft merken.

use super::download::{self, Dl};
use super::{curseforge, modrinth};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Query {
    pub query: String,
    /// mods | modpacks | resourcepacks | shaderpacks
    pub kind: String,
    /// both | modrinth | curseforge
    pub source: String,
    pub loaders: Vec<String>,
    pub version: String,
    pub categories: Vec<String>,
    /// "" | client | server
    pub env: String,
    /// relevance | downloads | newest | updated
    pub sort: String,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    pub source: String,
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub icon: String,
    pub author: String,
    pub downloads: u64,
    pub updated: String,
    pub loaders: Vec<String>,
    /// Läuft (auch) auf Servern
    pub server: bool,
    pub url: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ModFile {
    pub url: String,
    pub filename: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub primary: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ModVersion {
    pub source: String,
    pub project_id: String,
    pub version_id: String,
    pub name: String,
    pub date: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub files: Vec<ModFile>,
    pub deps: Vec<String>,
}

impl ModVersion {
    pub fn main_file(&self) -> Option<&ModFile> {
        self.files.iter().find(|f| f.primary).or(self.files.first())
    }
}

/// Wohin installiert wird: eine Instanz oder ein Server.
#[derive(Clone, Debug)]
pub struct Target {
    /// Spielordner (Instanz) bzw. Serverordner
    pub dir: PathBuf,
    /// Datei mit der Herkunft der Inhalte
    pub meta: PathBuf,
    pub mc: String,
    pub loader: String,
    pub server: bool,
}

/// Herkunft einer installierten Datei (für Anzeige und Updates).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tracked {
    pub kind: String,
    pub file: String,
    pub source: String,
    pub project_id: String,
    pub version_id: String,
    pub version_name: String,
    pub title: String,
    pub icon: String,
}

pub fn kind_dir(kind: &str) -> Option<&'static str> {
    match kind {
        "mods" => Some("mods"),
        "resourcepacks" => Some("resourcepacks"),
        "shaderpacks" => Some("shaderpacks"),
        _ => None,
    }
}

pub fn load_tracked(t: &Target) -> Vec<Tracked> {
    std::fs::read_to_string(&t.meta).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_tracked(t: &Target, list: &[Tracked]) -> Result<(), String> {
    if let Some(p) = t.meta.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::write(&t.meta, serde_json::to_string_pretty(list).unwrap()).map_err(|e| e.to_string())
}

/// Suche über eine oder beide Quellen. Bei „beide“ werden die Treffer abwechselnd gemischt.
pub async fn search(http: &reqwest::Client, cf_key: Option<&str>, q: &Query) -> Result<(Vec<Hit>, u64, Vec<String>), String> {
    let mut notes = vec![];
    let want_mr = q.source != "curseforge";
    let want_cf = q.source != "modrinth";
    let mr = if want_mr { Some(modrinth::search(http, q).await) } else { None };
    let cf = match (want_cf, cf_key) {
        (true, Some(k)) => Some(curseforge::search(http, k, q).await),
        (true, None) => {
            notes.push("curseforge_key".to_string());
            None
        }
        _ => None,
    };
    let (mut a, mut b, mut total) = (vec![], vec![], 0);
    match mr {
        Some(Ok((h, t))) => {
            a = h;
            total += t;
        }
        Some(Err(e)) => notes.push(format!("Modrinth: {e}")),
        None => {}
    }
    match cf {
        Some(Ok((h, t))) => {
            b = h;
            total += t;
        }
        Some(Err(e)) => notes.push(format!("CurseForge: {e}")),
        None => {}
    }
    if a.is_empty() && b.is_empty() && notes.iter().any(|n| n.contains(": ")) {
        return Err(notes.join(" · "));
    }
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut ia, mut ib) = (a.into_iter(), b.into_iter());
    loop {
        match (ia.next(), ib.next()) {
            (None, None) => break,
            (x, y) => {
                out.extend(x);
                out.extend(y);
            }
        }
    }
    Ok((out, total, notes))
}

/// Loader-Filter für eine Art: Mods brauchen den Loader (Quilt nimmt auch Fabric-Mods).
fn loaders_for(kind: &str, loader: &str) -> Vec<String> {
    if kind != "mods" {
        return vec![];
    }
    match loader {
        "quilt" => vec!["quilt".into(), "fabric".into()],
        "" | "vanilla" => vec![],
        l => vec![l.into()],
    }
}

async fn pick_version(
    http: &reqwest::Client,
    cf_key: Option<&str>,
    t: &Target,
    source: &str,
    project: &str,
    kind: &str,
) -> Result<Option<ModVersion>, String> {
    let list = if source == "curseforge" {
        let key = cf_key.ok_or("Für CurseForge fehlt der API-Schlüssel (Minecraft › Einstellungen).")?;
        let loader = if kind == "mods" { t.loader.as_str() } else { "" };
        curseforge::files(http, key, project, loader, &t.mc).await?
    } else {
        modrinth::versions(http, project, &loaders_for(kind, &t.loader), &t.mc).await?
    };
    Ok(list.into_iter().next())
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Manual {
    pub title: String,
    pub url: String,
    pub filename: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct InstallResult {
    pub installed: Vec<String>,
    pub manual: Vec<Manual>,
    pub skipped: Vec<String>,
}

async fn project_info(http: &reqwest::Client, cf_key: Option<&str>, source: &str, id: &str) -> (String, String, String) {
    if source == "curseforge" {
        if let (Some(k), Ok(n)) = (cf_key, id.parse::<u64>()) {
            if let Ok(h) = curseforge::mods_by_id(http, k, &[n]).await {
                if let Some(h) = h.into_iter().next() {
                    return (h.title, h.icon, h.url);
                }
            }
        }
        return (format!("CurseForge #{id}"), String::new(), format!("https://www.curseforge.com/projects/{id}"));
    }
    match modrinth::projects(http, &[id.to_string()]).await {
        Ok(p) if !p.is_empty() => {
            let (_, title, icon, slug, ptype) = p[0].clone();
            (title, icon, format!("https://modrinth.com/{ptype}/{slug}"))
        }
        _ => (id.to_string(), String::new(), format!("https://modrinth.com/project/{id}")),
    }
}

/// Projekt installieren (neueste passende Version) samt benötigter Abhängigkeiten.
pub async fn install(
    http: &reqwest::Client,
    cf_key: Option<&str>,
    t: &Target,
    source: &str,
    project: &str,
    kind: &str,
) -> Result<InstallResult, String> {
    let sub = kind_dir(kind).ok_or("Unbekannte Art")?;
    if t.server && kind != "mods" {
        return Err("Auf Servern lassen sich nur Mods installieren.".into());
    }
    let mut tracked = load_tracked(t);
    let mut res = InstallResult::default();
    let mut visited: HashSet<String> = HashSet::new();
    let mut queue: Vec<(String, bool)> = vec![(project.to_string(), true)];
    while let Some((pid, is_root)) = queue.pop() {
        if !visited.insert(pid.clone()) {
            continue;
        }
        let already = tracked.iter().any(|x| x.source == source && x.project_id == pid && x.kind == kind);
        if already && !is_root {
            continue;
        }
        let (title, icon, page) = project_info(http, cf_key, source, &pid).await;
        let Some(v) = pick_version(http, cf_key, t, source, &pid, kind).await? else {
            if is_root {
                return Err(format!("„{title}“ gibt es nicht für Minecraft {} ({}).", t.mc, t.loader));
            }
            res.skipped.push(title);
            continue;
        };
        let Some(f) = v.main_file().cloned() else { continue };
        if f.url.is_empty() {
            res.manual.push(Manual { title: title.clone(), url: page, filename: f.filename.clone() });
            continue;
        }
        if f.filename.contains(['/', '\\']) || f.filename.contains("..") {
            return Err("Ungültiger Dateiname".into());
        }
        let dir = t.dir.join(sub);
        // ältere Datei desselben Projekts ersetzen
        if let Some(old) = tracked.iter().find(|x| x.source == source && x.project_id == pid && x.kind == kind) {
            if old.file != f.filename {
                let _ = std::fs::remove_file(dir.join(&old.file));
                let _ = std::fs::remove_file(dir.join(format!("{}.disabled", old.file)));
            }
        }
        download::fetch_all(
            http,
            vec![Dl { url: f.url.clone(), path: dir.join(&f.filename), sha1: f.sha1.clone(), size: f.size }],
            |_, _| {},
        )
        .await?;
        tracked.retain(|x| !(x.source == source && x.project_id == pid && x.kind == kind));
        tracked.push(Tracked {
            kind: kind.into(),
            file: f.filename.clone(),
            source: source.into(),
            project_id: pid.clone(),
            version_id: v.version_id.clone(),
            version_name: v.name.clone(),
            title: title.clone(),
            icon,
        });
        save_tracked(t, &tracked)?;
        res.installed.push(title);
        if kind == "mods" {
            for d in v.deps.iter().rev() {
                queue.push((d.clone(), false));
            }
        }
    }
    Ok(res)
}

#[derive(Clone, Debug, Serialize)]
pub struct Update {
    pub kind: String,
    pub file: String,
    pub title: String,
    pub source: String,
    pub project_id: String,
    pub current: String,
    pub latest: String,
    #[serde(skip)]
    pub version: Option<ModVersion>,
}

fn files_in(t: &Target, kind: &str) -> Vec<(String, PathBuf)> {
    let Some(sub) = kind_dir(kind) else { return vec![] };
    std::fs::read_dir(t.dir.join(sub))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
        .filter(|(n, _)| {
            let b = n.trim_end_matches(".disabled");
            b.ends_with(".jar") || b.ends_with(".zip")
        })
        .collect()
}

/// Nach Updates suchen. Unbekannte Dateien werden über Modrinth erkannt und gemerkt.
pub async fn check_updates(http: &reqwest::Client, cf_key: Option<&str>, t: &Target) -> Result<Vec<Update>, String> {
    let mut tracked = load_tracked(t);
    let mut out = vec![];
    let kinds: &[&str] = if t.server { &["mods"] } else { &["mods", "resourcepacks", "shaderpacks"] };
    for kind in kinds {
        let files = files_in(t, kind);
        let mut by_hash: HashMap<String, String> = HashMap::new();
        for (name, path) in &files {
            let tr = tracked.iter().find(|x| x.kind == *kind && x.file == name.trim_end_matches(".disabled"));
            if tr.is_some_and(|x| x.source == "curseforge") {
                continue;
            }
            if let Some(h) = download::sha1_file(path) {
                by_hash.insert(h, name.clone());
            }
        }
        let hashes: Vec<String> = by_hash.keys().cloned().collect();
        // Unbekannte Dateien erkennen und merken
        let unknown: Vec<String> = hashes
            .iter()
            .filter(|h| !tracked.iter().any(|x| x.kind == *kind && Some(&x.file) == by_hash.get(*h).map(|n| n.trim_end_matches(".disabled").to_string()).as_ref()))
            .cloned()
            .collect();
        if !unknown.is_empty() {
            if let Ok(ids) = modrinth::identify(http, &unknown).await {
                let pids: Vec<String> = ids.iter().map(|(_, p, _)| p.clone()).collect();
                let info = modrinth::projects(http, &pids).await.unwrap_or_default();
                for (h, pid, vid) in ids {
                    let Some(name) = by_hash.get(&h) else { continue };
                    let (title, icon) = info.iter().find(|i| i.0 == pid).map(|i| (i.1.clone(), i.2.clone())).unwrap_or_default();
                    tracked.push(Tracked {
                        kind: kind.to_string(),
                        file: name.trim_end_matches(".disabled").into(),
                        source: "modrinth".into(),
                        project_id: pid,
                        version_id: vid,
                        title,
                        icon,
                        ..Default::default()
                    });
                }
            }
        }
        // Modrinth: alle Hashes auf einmal
        if let Ok(latest) = modrinth::latest_for(http, &hashes, &loaders_for(kind, &t.loader), &t.mc).await {
            for (h, v) in latest {
                let Some(name) = by_hash.get(&h) else { continue };
                if v.files.iter().any(|f| f.sha1.as_deref() == Some(h.as_str())) {
                    continue; // schon aktuell
                }
                let tr = tracked.iter().find(|x| x.kind == *kind && x.file == name.trim_end_matches(".disabled"));
                out.push(Update {
                    kind: kind.to_string(),
                    file: name.clone(),
                    title: tr.map(|x| x.title.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| name.clone()),
                    source: "modrinth".into(),
                    project_id: v.project_id.clone(),
                    current: tr.map(|x| x.version_name.clone()).unwrap_or_default(),
                    latest: v.name.clone(),
                    version: Some(v),
                });
            }
        }
        // CurseForge: einzeln je gemerktem Projekt
        if let Some(key) = cf_key {
            for tr in tracked.iter().filter(|x| x.kind == *kind && x.source == "curseforge") {
                let Some((name, _)) = files.iter().find(|(n, _)| n.trim_end_matches(".disabled") == tr.file) else { continue };
                let loader = if *kind == "mods" { t.loader.as_str() } else { "" };
                if let Ok(list) = curseforge::files(http, key, &tr.project_id, loader, &t.mc).await {
                    if let Some(v) = list.into_iter().next() {
                        if v.version_id != tr.version_id {
                            out.push(Update {
                                kind: kind.to_string(),
                                file: name.clone(),
                                title: tr.title.clone(),
                                source: "curseforge".into(),
                                project_id: tr.project_id.clone(),
                                current: tr.version_name.clone(),
                                latest: v.name.clone(),
                                version: Some(v),
                            });
                        }
                    }
                }
            }
        }
    }
    save_tracked(t, &tracked)?;
    Ok(out)
}

/// Ein Update einspielen (neue Datei laden, alte entfernen; ausgeschaltet bleibt ausgeschaltet).
pub async fn apply_update(http: &reqwest::Client, t: &Target, u: &Update) -> Result<Option<Manual>, String> {
    let v = u.version.as_ref().ok_or("Keine Versionsdaten")?;
    let f = v.main_file().ok_or("Version ohne Datei")?;
    let sub = kind_dir(&u.kind).ok_or("Unbekannte Art")?;
    let dir = t.dir.join(sub);
    if f.url.is_empty() {
        return Ok(Some(Manual { title: u.title.clone(), url: format!("https://www.curseforge.com/projects/{}", u.project_id), filename: f.filename.clone() }));
    }
    if f.filename.contains(['/', '\\']) || f.filename.contains("..") {
        return Err("Ungültiger Dateiname".into());
    }
    let disabled = u.file.ends_with(".disabled");
    let target_name = if disabled { format!("{}.disabled", f.filename) } else { f.filename.clone() };
    download::fetch_all(http, vec![Dl { url: f.url.clone(), path: dir.join(&f.filename), sha1: f.sha1.clone(), size: f.size }], |_, _| {}).await?;
    if disabled {
        std::fs::rename(dir.join(&f.filename), dir.join(&target_name)).map_err(|e| e.to_string())?;
    }
    if u.file != target_name {
        let _ = std::fs::remove_file(dir.join(&u.file));
    }
    let mut tracked = load_tracked(t);
    let base = u.file.trim_end_matches(".disabled");
    let old = tracked.iter().find(|x| x.kind == u.kind && x.file == base).cloned().unwrap_or_default();
    tracked.retain(|x| !(x.kind == u.kind && x.file == base));
    tracked.push(Tracked {
        kind: u.kind.clone(),
        file: f.filename.clone(),
        source: u.source.clone(),
        project_id: u.project_id.clone(),
        version_id: v.version_id.clone(),
        version_name: v.name.clone(),
        title: if old.title.is_empty() { u.title.clone() } else { old.title },
        icon: old.icon,
    });
    save_tracked(t, &tracked)?;
    Ok(None)
}

/// Datei löschen und aus der Herkunftsliste nehmen.
pub fn remove(t: &Target, kind: &str, file: &str) -> Result<(), String> {
    let sub = kind_dir(kind).ok_or("Unbekannte Art")?;
    if file.contains(['/', '\\']) || file.contains("..") {
        return Err("Ungültiger Dateiname".into());
    }
    std::fs::remove_file(t.dir.join(sub).join(file)).map_err(|e| e.to_string())?;
    let base = file.trim_end_matches(".disabled");
    let mut tracked = load_tracked(t);
    tracked.retain(|x| !(x.kind == kind && x.file == base));
    save_tracked(t, &tracked)
}

/// Herkunft für eine Datei (zur Anzeige in der Liste).
pub fn lookup<'a>(tracked: &'a [Tracked], kind: &str, file: &str) -> Option<&'a Tracked> {
    let base = file.trim_end_matches(".disabled");
    tracked.iter().find(|x| x.kind == kind && x.file == base)
}

pub fn instance_target(root: &Path, inst: &super::instances::Instance) -> Target {
    Target {
        dir: super::instances::game_dir(root, &inst.id),
        meta: super::instances::path(root, &inst.id).join("content.json"),
        mc: inst.mc_version.clone(),
        loader: inst.loader.clone(),
        server: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loaderfilter() {
        assert_eq!(loaders_for("mods", "quilt"), vec!["quilt", "fabric"]);
        assert!(loaders_for("shaderpacks", "fabric").is_empty());
        assert!(loaders_for("mods", "vanilla").is_empty());
    }

    /// Manuell (Internet): echte Installation von Sodium samt Abhängigkeiten in einen Testordner
    #[test]
    #[ignore]
    fn echte_installation() {
        let dir = std::env::temp_dir().join("ml-content-test");
        let _ = std::fs::remove_dir_all(&dir);
        let t = Target { dir: dir.clone(), meta: dir.join("content.json"), mc: "1.21.4".into(), loader: "fabric".into(), server: false };
        let http = reqwest::Client::builder().user_agent("MultiLink-Test").build().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // Fabric API ist eine typische Abhängigkeit (z. B. von Mod Menu)
        let r = rt.block_on(install(&http, None, &t, "modrinth", "modmenu", "mods")).unwrap();
        println!("{r:?}");
        assert!(r.installed.len() >= 2, "Mod + Abhängigkeit erwartet");
        let ups = rt.block_on(check_updates(&http, None, &t)).unwrap();
        println!("Updates: {}", ups.len());
        let q = Query { kind: "mods".into(), source: "modrinth".into(), query: "sodium".into(), limit: 5, ..Default::default() };
        let (hits, total, _) = rt.block_on(search(&http, None, &q)).unwrap();
        assert!(!hits.is_empty() && total > 0);
    }
}
