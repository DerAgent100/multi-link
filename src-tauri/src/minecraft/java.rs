//! Passende Java-Laufzeit von Mojang laden (gleiche Quelle wie der offizielle Launcher).

use super::download::{self, Dl};
use serde_json::Value;
use std::path::{Path, PathBuf};

const ALL: &str =
    "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

/// Laufzeit-Komponente aus dem Versions-JSON, z. B. `java-runtime-delta` (Java 21) oder `jre-legacy` (Java 8).
pub fn component(merged: &Value) -> String {
    merged["javaVersion"]["component"].as_str().unwrap_or("jre-legacy").to_string()
}

pub fn major(merged: &Value) -> u64 {
    merged["javaVersion"]["majorVersion"].as_u64().unwrap_or(8)
}

pub fn dir(root: &Path, component: &str) -> PathBuf {
    root.join("runtime").join(component)
}

/// `javaw.exe` (ohne Konsolenfenster) bzw. `java.exe` der Komponente.
pub fn exe(root: &Path, component: &str, console: bool) -> PathBuf {
    dir(root, component).join("bin").join(if console { "java.exe" } else { "javaw.exe" })
}

/// Laufzeit sicherstellen; liefert den Pfad zu `javaw.exe`.
pub async fn ensure(
    http: &reqwest::Client,
    root: &Path,
    component: &str,
    progress: impl Fn(usize, usize) + Send + Sync,
) -> Result<PathBuf, String> {
    let base = dir(root, component);
    let marker = base.join(".multilink-ok");
    let javaw = exe(root, component, false);
    if marker.exists() && javaw.exists() {
        return Ok(javaw);
    }
    let all: Value = download::get_json(http, ALL).await?;
    let entry = &all["windows-x64"][component][0];
    let url = entry["manifest"]["url"]
        .as_str()
        .ok_or_else(|| format!("Java-Laufzeit {component} für Windows nicht gefunden"))?;
    let manifest: Value = download::get_json(http, url).await?;
    let mut items = vec![];
    for (name, f) in manifest["files"].as_object().into_iter().flatten() {
        let path = base.join(name);
        match f["type"].as_str() {
            Some("directory") => {
                let _ = std::fs::create_dir_all(&path);
            }
            Some("file") => {
                let raw = &f["downloads"]["raw"];
                if let Some(u) = raw["url"].as_str() {
                    items.push(Dl {
                        url: u.into(),
                        path,
                        sha1: raw["sha1"].as_str().map(str::to_string),
                        size: raw["size"].as_u64(),
                    });
                }
            }
            _ => {}
        }
    }
    download::fetch_all(http, items, progress).await?;
    if !javaw.exists() {
        return Err(format!("Java ({component}) wurde nicht vollständig geladen"));
    }
    let _ = std::fs::write(&marker, entry["version"]["name"].as_str().unwrap_or("ok"));
    Ok(javaw)
}
