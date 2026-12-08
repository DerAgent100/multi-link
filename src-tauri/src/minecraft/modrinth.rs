//! Modrinth-Schnittstelle (öffentlich, ohne Schlüssel): Suche, Projekte, Versionen, Hash-Abgleich.

use super::content::{Hit, ModFile, ModVersion, Query};
use super::download;
use serde_json::{json, Value};

const API: &str = "https://api.modrinth.com/v2";

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

pub fn project_type(kind: &str) -> &'static str {
    match kind {
        "modpacks" => "modpack",
        "resourcepacks" => "resourcepack",
        "shaderpacks" => "shader",
        _ => "mod",
    }
}

pub async fn search(http: &reqwest::Client, q: &Query) -> Result<(Vec<Hit>, u64), String> {
    let mut facets: Vec<Vec<String>> = vec![vec![format!("project_type:{}", project_type(&q.kind))]];
    if !q.loaders.is_empty() && (q.kind == "mods" || q.kind == "modpacks") {
        facets.push(q.loaders.iter().map(|l| format!("categories:{l}")).collect());
    }
    if !q.version.is_empty() {
        facets.push(vec![format!("versions:{}", q.version)]);
    }
    for c in &q.categories {
        facets.push(vec![format!("categories:{c}")]);
    }
    if q.env == "server" {
        facets.push(vec!["server_side:required".into(), "server_side:optional".into()]);
    } else if q.env == "client" {
        facets.push(vec!["client_side:required".into(), "client_side:optional".into()]);
    }
    let index = match q.sort.as_str() {
        "downloads" => "downloads",
        "newest" => "newest",
        "updated" => "updated",
        _ => "relevance",
    };
    let url = format!(
        "{API}/search?query={}&facets={}&index={index}&limit={}&offset={}",
        enc(&q.query),
        enc(&serde_json::to_string(&facets).unwrap()),
        q.limit.clamp(1, 50),
        q.offset
    );
    let v: Value = download::get_json(http, &url).await?;
    let hits = v["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| Hit {
            source: "modrinth".into(),
            id: h["project_id"].as_str().unwrap_or_default().into(),
            slug: h["slug"].as_str().unwrap_or_default().into(),
            title: h["title"].as_str().unwrap_or_default().into(),
            description: h["description"].as_str().unwrap_or_default().into(),
            icon: h["icon_url"].as_str().unwrap_or_default().into(),
            author: h["author"].as_str().unwrap_or_default().into(),
            downloads: h["downloads"].as_u64().unwrap_or(0),
            updated: h["date_modified"].as_str().unwrap_or_default().into(),
            loaders: h["categories"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|c| ["fabric", "forge", "neoforge", "quilt"].contains(c))
                .map(str::to_string)
                .collect(),
            server: h["server_side"].as_str() != Some("unsupported"),
            url: format!("https://modrinth.com/{}/{}", h["project_type"].as_str().unwrap_or("mod"), h["slug"].as_str().unwrap_or_default()),
        })
        .collect();
    Ok((hits, v["total_hits"].as_u64().unwrap_or(0)))
}

fn parse_version(project: &str, v: &Value) -> ModVersion {
    ModVersion {
        source: "modrinth".into(),
        project_id: v["project_id"].as_str().unwrap_or(project).into(),
        version_id: v["id"].as_str().unwrap_or_default().into(),
        name: v["version_number"].as_str().unwrap_or_default().into(),
        date: v["date_published"].as_str().unwrap_or_default().into(),
        game_versions: v["game_versions"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
        loaders: v["loaders"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
        files: v["files"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|f| ModFile {
                url: f["url"].as_str().unwrap_or_default().into(),
                filename: f["filename"].as_str().unwrap_or_default().into(),
                sha1: f["hashes"]["sha1"].as_str().map(str::to_string),
                size: f["size"].as_u64(),
                primary: f["primary"].as_bool().unwrap_or(false),
            })
            .collect(),
        deps: v["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["dependency_type"].as_str() == Some("required"))
            .filter_map(|d| d["project_id"].as_str().map(str::to_string))
            .collect(),
    }
}

/// Passende Versionen eines Projekts, neueste zuerst. Leere Filter = keine Einschränkung.
pub async fn versions(http: &reqwest::Client, project: &str, loaders: &[String], game_version: &str) -> Result<Vec<ModVersion>, String> {
    let mut url = format!("{API}/project/{}/version", enc(project));
    let mut params = vec![];
    if !loaders.is_empty() {
        params.push(format!("loaders={}", enc(&serde_json::to_string(loaders).unwrap())));
    }
    if !game_version.is_empty() {
        params.push(format!("game_versions={}", enc(&json!([game_version]).to_string())));
    }
    if !params.is_empty() {
        url.push('?');
        url.push_str(&params.join("&"));
    }
    let v: Value = download::get_json(http, &url).await?;
    let mut list: Vec<ModVersion> = v.as_array().into_iter().flatten().map(|x| parse_version(project, x)).collect();
    list.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(list)
}

pub async fn project(http: &reqwest::Client, id: &str) -> Result<Value, String> {
    download::get_json(http, &format!("{API}/project/{}", enc(id))).await
}

/// Dateien über ihren SHA-1 erkennen: Hash → (Projekt-ID, Versions-ID)
pub async fn identify(http: &reqwest::Client, hashes: &[String]) -> Result<Vec<(String, String, String)>, String> {
    if hashes.is_empty() {
        return Ok(vec![]);
    }
    let r = http
        .post(format!("{API}/version_files"))
        .json(&json!({ "hashes": hashes, "algorithm": "sha1" }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    Ok(v.as_object()
        .into_iter()
        .flatten()
        .map(|(h, ver)| {
            (h.clone(), ver["project_id"].as_str().unwrap_or_default().to_string(), ver["id"].as_str().unwrap_or_default().to_string())
        })
        .collect())
}

/// Neueste passende Version je Datei-Hash (für Updates). Hash → neueste Version
pub async fn latest_for(
    http: &reqwest::Client,
    hashes: &[String],
    loaders: &[String],
    game_version: &str,
) -> Result<Vec<(String, ModVersion)>, String> {
    if hashes.is_empty() {
        return Ok(vec![]);
    }
    let mut body = json!({ "hashes": hashes, "algorithm": "sha1", "game_versions": [game_version] });
    if !loaders.is_empty() {
        body["loaders"] = json!(loaders);
    }
    let r = http.post(format!("{API}/version_files/update")).json(&body).send().await.map_err(|e| e.to_string())?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    Ok(v.as_object().into_iter().flatten().map(|(h, ver)| (h.clone(), parse_version("", ver))).collect())
}

/// Projekt-Infos (Titel, Symbol) für mehrere IDs: ID → (Titel, Symbol, Slug, Typ)
pub async fn projects(http: &reqwest::Client, ids: &[String]) -> Result<Vec<(String, String, String, String, String)>, String> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let v: Value = download::get_json(http, &format!("{API}/projects?ids={}", enc(&serde_json::to_string(ids).unwrap()))).await?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            (
                p["id"].as_str().unwrap_or_default().to_string(),
                p["title"].as_str().unwrap_or_default().to_string(),
                p["icon_url"].as_str().unwrap_or_default().to_string(),
                p["slug"].as_str().unwrap_or_default().to_string(),
                p["project_type"].as_str().unwrap_or("mod").to_string(),
            )
        })
        .collect())
}
