//! Parallele Downloads mit Prüfsumme (SHA-1), Wiederholung und Fortschritt.

use futures_util::StreamExt;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Dl {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

pub async fn get_json<T: DeserializeOwned>(http: &reqwest::Client, url: &str) -> Result<T, String> {
    let r = http.get(url).send().await.map_err(|e| format!("{url}: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("{url}: HTTP {}", r.status()));
    }
    r.json::<T>().await.map_err(|e| format!("{url}: {e}"))
}

pub async fn get_text(http: &reqwest::Client, url: &str) -> Result<String, String> {
    let r = http.get(url).send().await.map_err(|e| format!("{url}: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("{url}: HTTP {}", r.status()));
    }
    r.text().await.map_err(|e| format!("{url}: {e}"))
}

pub fn sha1_file(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    Some(sha1_smol::Sha1::from(&data).digest().to_string())
}

/// Datei schon vorhanden und (soweit bekannt) passend?
fn is_ok(d: &Dl) -> bool {
    let Ok(meta) = std::fs::metadata(&d.path) else { return false };
    if let Some(size) = d.size {
        return meta.len() == size;
    }
    match &d.sha1 {
        Some(h) => sha1_file(&d.path).is_some_and(|x| x.eq_ignore_ascii_case(h)),
        None => meta.len() > 0,
    }
}

async fn fetch_one(http: &reqwest::Client, d: &Dl) -> Result<(), String> {
    let mut last = String::new();
    for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(600 * attempt)).await;
        }
        let res = async {
            let r = http.get(&d.url).send().await.map_err(|e| e.to_string())?;
            if !r.status().is_success() {
                return Err(format!("HTTP {}", r.status()));
            }
            let bytes = r.bytes().await.map_err(|e| e.to_string())?;
            if let Some(h) = &d.sha1 {
                let got = sha1_smol::Sha1::from(&bytes).digest().to_string();
                if !got.eq_ignore_ascii_case(h) {
                    return Err("Prüfsumme stimmt nicht".to_string());
                }
            }
            if let Some(parent) = d.path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let tmp = d.path.with_extension("part");
            std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &d.path).map_err(|e| e.to_string())
        }
        .await;
        match res {
            Ok(()) => return Ok(()),
            Err(e) => last = e,
        }
    }
    Err(format!("{}: {last}", d.url))
}

/// Lädt alle fehlenden Dateien (16 gleichzeitig). `progress(fertig, gesamt)`.
pub async fn fetch_all(
    http: &reqwest::Client,
    items: Vec<Dl>,
    progress: impl Fn(usize, usize) + Send + Sync,
) -> Result<(), String> {
    let missing: Vec<Dl> = items.into_iter().filter(|d| !d.url.is_empty() && !is_ok(d)).collect();
    let total = missing.len();
    if total == 0 {
        return Ok(());
    }
    progress(0, total);
    let done = Arc::new(AtomicUsize::new(0));
    let results: Vec<Result<(), String>> = futures_util::stream::iter(missing)
        .map(|d| {
            let done = done.clone();
            let progress = &progress;
            async move {
                let r = fetch_one(http, &d).await;
                let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                if n % 10 == 0 || n == total {
                    progress(n, total);
                }
                r
            }
        })
        .buffer_unordered(16)
        .collect()
        .await;
    let errors: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!("{} Downloads fehlgeschlagen, z. B. {}", errors.len(), errors[0]))
    }
}
