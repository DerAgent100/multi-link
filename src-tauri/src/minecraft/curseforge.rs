//! CurseForge-Schnittstelle (braucht einen eigenen, kostenlosen API-Schlüssel).
//! Dateien, deren Autoren keinen Download über Drittprogramme erlauben, liefern keine
//! Download-Adresse – die muss der Nutzer selbst im Browser laden.

use super::content::{Hit, ModFile, ModVersion, Query};
use serde_json::{json, Value};

const API: &str = "https://api.curseforge.com/v1";
const MINECRAFT: u32 = 432;

pub fn class_id(kind: &str) -> u32 {
    match kind {
        "modpacks" => 4471,
        "resourcepacks" => 12,
        "shaderpacks" => 6552,
        _ => 6,
    }
}

pub fn loader_type(loader: &str) -> Option<u32> {
    match loader {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

fn loader_name(t: u64) -> Option<&'static str> {
    match t {
        1 => Some("forge"),
        4 => Some("fabric"),
        5 => Some("quilt"),
        6 => Some("neoforge"),
        _ => None,
    }
}

async fn get(http: &reqwest::Client, key: &str, path: &str) -> Result<Value, String> {
    let r = http.get(format!("{API}{path}")).header("x-api-key", key).header("Accept", "application/json").send().await.map_err(|e| e.to_string())?;
    if r.status().as_u16() == 403 {
        return Err("CurseForge lehnt den API-Schlüssel ab.".into());
    }
    if !r.status().is_success() {
        return Err(format!("CurseForge: HTTP {}", r.status()));
    }
    r.json().await.map_err(|e| e.to_string())
}

async fn post(http: &reqwest::Client, key: &str, path: &str, body: Value) -> Result<Value, String> {
    let r = http.post(format!("{API}{path}")).header("x-api-key", key).json(&body).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("CurseForge: HTTP {}", r.status()));
    }
    r.json().await.map_err(|e| e.to_string())
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn hit(m: &Value, kind: &str) -> Hit {
    let mut loaders: Vec<String> = m["latestFilesIndexes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| i["modLoader"].as_u64().and_then(loader_name))
        .map(str::to_string)
        .collect();
    loaders.sort();
    loaders.dedup();
    let section = match kind {
        "modpacks" => "modpacks",
        "resourcepacks" => "texture-packs",
        "shaderpacks" => "shaders",
        _ => "mc-mods",
    };
    Hit {
        source: "curseforge".into(),
        id: m["id"].as_u64().unwrap_or(0).to_string(),
        slug: m["slug"].as_str().unwrap_or_default().into(),
        title: m["name"].as_str().unwrap_or_default().into(),
        description: m["summary"].as_str().unwrap_or_default().into(),
        icon: m["logo"]["thumbnailUrl"].as_str().unwrap_or_default().into(),
        author: m["authors"][0]["name"].as_str().unwrap_or_default().into(),
        downloads: m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
        updated: m["dateModified"].as_str().unwrap_or_default().into(),
        loaders,
        server: true,
        url: m["links"]["websiteUrl"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/{section}/{}", m["slug"].as_str().unwrap_or_default())),
    }
}

pub async fn search(http: &reqwest::Client, key: &str, q: &Query) -> Result<(Vec<Hit>, u64), String> {
    let sort = match q.sort.as_str() {
        "downloads" => 6,
        "newest" => 11,
        "updated" => 3,
        _ => 2,
    };
    let mut path = format!(
        "/mods/search?gameId={MINECRAFT}&classId={}&searchFilter={}&sortField={sort}&sortOrder=desc&pageSize={}&index={}",
        class_id(&q.kind),
        enc(&q.query),
        q.limit.clamp(1, 50),
        q.offset
    );
    if !q.version.is_empty() {
        path.push_str(&format!("&gameVersion={}", enc(&q.version)));
    }
    if q.loaders.len() == 1 && (q.kind == "mods" || q.kind == "modpacks") {
        if let Some(t) = loader_type(&q.loaders[0]) {
            path.push_str(&format!("&modLoaderType={t}"));
        }
    }
    let v = get(http, key, &path).await?;
    let hits = v["data"].as_array().into_iter().flatten().map(|m| hit(m, &q.kind)).collect();
    Ok((hits, v["pagination"]["totalCount"].as_u64().unwrap_or(0)))
}

fn parse_file(project: &str, f: &Value) -> ModVersion {
    let game_versions: Vec<String> = f["gameVersions"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    ModVersion {
        source: "curseforge".into(),
        project_id: f["modId"].as_u64().map(|x| x.to_string()).unwrap_or_else(|| project.into()),
        version_id: f["id"].as_u64().unwrap_or(0).to_string(),
        name: f["displayName"].as_str().unwrap_or_default().into(),
        date: f["fileDate"].as_str().unwrap_or_default().into(),
        loaders: game_versions.iter().map(|g| g.to_lowercase()).filter(|g| ["forge", "fabric", "quilt", "neoforge"].contains(&g.as_str())).collect(),
        game_versions,
        files: vec![ModFile {
            url: f["downloadUrl"].as_str().unwrap_or_default().into(),
            filename: f["fileName"].as_str().unwrap_or_default().into(),
            sha1: f["hashes"].as_array().into_iter().flatten().find(|h| h["algo"].as_u64() == Some(1)).and_then(|h| h["value"].as_str()).map(str::to_string),
            size: f["fileLength"].as_u64(),
            primary: true,
        }],
        deps: f["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["relationType"].as_u64() == Some(3))
            .filter_map(|d| d["modId"].as_u64().map(|x| x.to_string()))
            .collect(),
    }
}

/// Dateien eines Projekts, neueste zuerst (gefiltert nach Minecraft-Version und Loader).
pub async fn files(http: &reqwest::Client, key: &str, project: &str, loader: &str, game_version: &str) -> Result<Vec<ModVersion>, String> {
    let mut path = format!("/mods/{}/files?pageSize=50", enc(project));
    if !game_version.is_empty() {
        path.push_str(&format!("&gameVersion={}", enc(game_version)));
    }
    if let Some(t) = loader_type(loader) {
        path.push_str(&format!("&modLoaderType={t}"));
    }
    let v = get(http, key, &path).await?;
    let mut list: Vec<ModVersion> = v["data"].as_array().into_iter().flatten().map(|f| parse_file(project, f)).collect();
    list.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(list)
}

/// Mehrere Dateien auf einmal (für Modpacks).
pub async fn files_by_id(http: &reqwest::Client, key: &str, ids: &[u64]) -> Result<Vec<ModVersion>, String> {
    let mut out = vec![];
    for chunk in ids.chunks(200) {
        let v = post(http, key, "/mods/files", json!({ "fileIds": chunk })).await?;
        out.extend(v["data"].as_array().into_iter().flatten().map(|f| parse_file("", f)));
    }
    Ok(out)
}

/// Projekt-Infos (Name, Slug, Adresse) für mehrere IDs.
pub async fn mods_by_id(http: &reqwest::Client, key: &str, ids: &[u64]) -> Result<Vec<Hit>, String> {
    let mut out = vec![];
    for chunk in ids.chunks(200) {
        let v = post(http, key, "/mods", json!({ "modIds": chunk })).await?;
        out.extend(v["data"].as_array().into_iter().flatten().map(|m| hit(m, "mods")));
    }
    Ok(out)
}

/// Klasse (Mods 6, Ressourcenpakete 12, Shader 6552 …) je Projekt-ID.
pub async fn classes(http: &reqwest::Client, key: &str, ids: &[u64]) -> Result<std::collections::HashMap<u64, u64>, String> {
    let mut out = std::collections::HashMap::new();
    for chunk in ids.chunks(200) {
        let v = post(http, key, "/mods", json!({ "modIds": chunk })).await?;
        for m in v["data"].as_array().into_iter().flatten() {
            if let (Some(id), Some(c)) = (m["id"].as_u64(), m["classId"].as_u64()) {
                out.insert(id, c);
            }
        }
    }
    Ok(out)
}
