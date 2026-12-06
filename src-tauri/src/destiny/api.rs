//! Bungie-API-Aufrufe mit Anmeldung und Drosselung.

use super::{auth, DestinyState};
use crate::secrets;
use serde_json::Value;
use std::time::{Duration, Instant};

pub const ROOT: &str = "https://www.bungie.net";
pub const BASE: &str = "https://www.bungie.net/Platform";

/// API-Schlüssel: beim Bauen eingesetzt, sonst der in den Einstellungen hinterlegte.
pub fn api_key() -> Option<String> {
    option_env!("BUNGIE_API_KEY")
        .map(String::from)
        .filter(|s| !s.is_empty())
        .or_else(|| secrets::get("bungie_api_key"))
}

pub fn client_id(settings_id: &str) -> Option<String> {
    option_env!("BUNGIE_CLIENT_ID")
        .map(String::from)
        .filter(|s| !s.is_empty())
        .or_else(|| Some(settings_id.trim().to_string()).filter(|s| !s.is_empty()))
}

pub fn client_secret() -> Option<String> {
    option_env!("BUNGIE_CLIENT_SECRET")
        .map(String::from)
        .filter(|s| !s.is_empty())
        .or_else(|| secrets::get("bungie_client_secret"))
}

fn check(v: Value) -> Result<Value, String> {
    let code = v["ErrorCode"].as_i64().unwrap_or(0);
    if code == 1 {
        return Ok(v["Response"].clone());
    }
    let msg = v["Message"].as_str().unwrap_or("Bungie-API-Fehler");
    match code {
        5 => Err("Bungie-Wartungsarbeiten – bitte später erneut versuchen.".into()),
        99 | 2106 | 2111 => Err("NOT_LOGGED_IN".into()),
        1623 => Err("ITEM_NOT_FOUND".into()),
        1642 => Err(format!("Kein Platz: {msg}")),
        _ => Err(format!("{msg} (Code {code})")),
    }
}

/// GET mit Anmeldung (falls vorhanden).
pub async fn get(http: &reqwest::Client, st: &DestinyState, path: &str, need_auth: bool) -> Result<Value, String> {
    let key = api_key().ok_or("NO_API_KEY")?;
    let mut req = http.get(url_for(path)).header("X-API-Key", key);
    if need_auth {
        let token = auth::access_token(http, st).await?;
        req = req.bearer_auth(token);
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    if resp.status() == 401 {
        return Err("NOT_LOGGED_IN".into());
    }
    check(resp.json().await.map_err(|e| e.to_string())?)
}

/// POST-Aktion (Verschieben, Ausrüsten …). Bungie erlaubt nur wenige pro Sekunde,
/// daher laufen Aktionen nacheinander mit Mindestabstand; bei Drosselung wird gewartet.
pub async fn action(http: &reqwest::Client, st: &DestinyState, path: &str, body: Value) -> Result<Value, String> {
    let key = api_key().ok_or("NO_API_KEY")?;
    let mut last = st.action_lock.lock().await;
    for attempt in 0..3 {
        if let Some(t) = *last {
            let wait = Duration::from_millis(120).saturating_sub(t.elapsed());
            tokio::time::sleep(wait).await;
        }
        let token = auth::access_token(http, st).await?;
        let resp = http
            .post(url_for(path))
            .header("X-API-Key", &key)
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        *last = Some(Instant::now());
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        let code = v["ErrorCode"].as_i64().unwrap_or(0);
        // 36/51 = gedrosselt -> kurz warten und erneut versuchen
        if (code == 36 || code == 51) && attempt < 2 {
            let secs = v["ThrottleSeconds"].as_u64().unwrap_or(1).max(1);
            tokio::time::sleep(Duration::from_secs(secs)).await;
            continue;
        }
        return check(v);
    }
    Err("Bungie drosselt gerade – bitte kurz warten.".into())
}

/// Öffentliche Abfrage ohne Anmeldung, aber mit API-Schlüssel (z. B. Manifest).
pub async fn get_public(http: &reqwest::Client, url: &str) -> Result<Value, String> {
    let key = api_key().ok_or("NO_API_KEY")?;
    let resp = http.get(url).header("X-API-Key", key).send().await.map_err(|e| e.to_string())?;
    check(resp.json().await.map_err(|e| e.to_string())?)
}

/// Destiny-1-Pfade beginnen mit "/d1/" und liegen außerhalb von /Platform
fn url_for(path: &str) -> String {
    if path.starts_with("/d1/") { format!("{ROOT}{path}") } else { format!("{BASE}{path}") }
}

pub fn icon(path: &str) -> String {
    if path.is_empty() { String::new() } else if path.starts_with("http") { path.into() } else { format!("{ROOT}{path}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fehlercodes_werden_uebersetzt() {
        assert_eq!(check(json!({"ErrorCode": 1, "Response": {"a": 1}})).unwrap()["a"], 1);
        assert_eq!(check(json!({"ErrorCode": 99, "Message": "x"})).unwrap_err(), "NOT_LOGGED_IN");
        assert!(check(json!({"ErrorCode": 5})).unwrap_err().contains("Wartung"));
    }

    #[test]
    fn icon_pfad_wird_ergaenzt() {
        assert_eq!(icon("/common/a.png"), "https://www.bungie.net/common/a.png");
        assert_eq!(icon(""), "");
    }
}
