//! Anmeldung bei Bungie (OAuth) – wie bei DIM: Browser öffnen, auf bungie.net anmelden,
//! über die Weiterleitungsseite (GitHub Pages) per `multilink://auth?...` zurück in die App.

use super::{api, DestinyState};
use crate::{db, secrets};
use serde::Serialize;
use serde_json::Value;

pub const REDIRECT_PAGE: &str = "https://deragent100.github.io/multi-link/auth/";

#[derive(Serialize, Clone, Default)]
pub struct AuthStatus {
    pub logged_in: bool,
    pub membership_id: String,
    /// Fehlt etwas in der Einrichtung? (api_key / client_id)
    pub missing: Vec<String>,
}

/// Gespeichert als "ablauf|wert" im Anmeldeinformationsspeicher
fn store_token(name: &str, value: &str, expires_at: i64) {
    let _ = secrets::set_raw(name, &format!("{expires_at}|{value}"));
}

fn load_token(name: &str) -> Option<(i64, String)> {
    let raw = secrets::get(name)?;
    let (exp, val) = raw.split_once('|')?;
    Some((exp.parse().ok()?, val.to_string()))
}

pub fn status(settings_client_id: &str) -> AuthStatus {
    let mut missing = vec![];
    if api::api_key().is_none() {
        missing.push("api_key".to_string());
    }
    if api::client_id(settings_client_id).is_none() {
        missing.push("client_id".to_string());
    }
    let now = db::now();
    let access_ok = load_token("bungie_access").is_some_and(|(e, _)| e > now + 60);
    let refresh_ok = load_token("bungie_refresh").is_some_and(|(e, _)| e > now + 60);
    AuthStatus {
        logged_in: access_ok || refresh_ok,
        membership_id: secrets::get("bungie_membership").unwrap_or_default(),
        missing,
    }
}

pub fn new_state() -> String {
    let mut buf = [0u8; 16];
    let _ = getrandom::fill(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn authorize_url(client_id: &str, state: &str) -> String {
    format!("https://www.bungie.net/en/OAuth/Authorize?client_id={client_id}&response_type=code&state={state}")
}

pub fn logout() {
    for n in ["bungie_access", "bungie_refresh", "bungie_membership"] {
        let _ = secrets::set_raw(n, "");
    }
}

/// Tauscht Code oder Refresh-Token gegen neue Token.
async fn token_request(http: &reqwest::Client, client_id: &str, form: &[(&str, &str)]) -> Result<(), String> {
    let key = api::api_key().ok_or("NO_API_KEY")?;
    let mut fields: Vec<(&str, &str)> = form.to_vec();
    let secret = api::client_secret();
    let mut req = http.post(format!("{}/App/OAuth/Token/", api::BASE)).header("X-API-Key", key);
    match &secret {
        Some(s) => req = req.basic_auth(client_id, Some(s)),
        None => fields.push(("client_id", client_id)), // öffentlicher Client
    }
    let resp = req.form(&fields).send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let v: Value = resp.json().await.map_err(|e| e.to_string())?;
    let Some(access) = v["access_token"].as_str() else {
        let desc = v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("unbekannt");
        return Err(format!("Anmeldung fehlgeschlagen ({status}): {desc}"));
    };
    let now = db::now();
    store_token("bungie_access", access, now + v["expires_in"].as_i64().unwrap_or(3600));
    if let Some(refresh) = v["refresh_token"].as_str() {
        store_token("bungie_refresh", refresh, now + v["refresh_expires_in"].as_i64().unwrap_or(7_776_000));
    }
    if let Some(m) = v["membership_id"].as_str() {
        let _ = secrets::set_raw("bungie_membership", m);
    }
    Ok(())
}

/// Schließt die Anmeldung mit dem Code aus dem Rücksprung ab.
pub async fn complete(http: &reqwest::Client, st: &DestinyState, client_id: &str, code: &str, state: Option<&str>) -> Result<(), String> {
    if let Some(s) = state {
        let expected = st.pending_state.lock().unwrap().clone();
        if expected.as_deref() != Some(s) {
            return Err("Ungültiger Anmelde-Rücksprung (state passt nicht). Bitte erneut anmelden.".into());
        }
    }
    *st.pending_state.lock().unwrap() = None;
    token_request(http, client_id, &[("grant_type", "authorization_code"), ("code", code.trim())]).await
}

/// Liefert ein gültiges Zugriffs-Token und erneuert es bei Bedarf.
pub async fn access_token(http: &reqwest::Client, st: &DestinyState) -> Result<String, String> {
    let _guard = st.token_lock.lock().await;
    let now = db::now();
    if let Some((exp, tok)) = load_token("bungie_access") {
        if exp > now + 60 {
            return Ok(tok);
        }
    }
    let (rexp, refresh) = load_token("bungie_refresh").ok_or("NOT_LOGGED_IN")?;
    if rexp <= now + 60 {
        return Err("NOT_LOGGED_IN".into());
    }
    let setting = st.client_id_setting.read().unwrap().clone();
    let client_id = api::client_id(&setting).ok_or("NO_CLIENT_ID")?;
    token_request(http, &client_id, &[("grant_type", "refresh_token"), ("refresh_token", &refresh)]).await?;
    load_token("bungie_access").map(|(_, t)| t).ok_or("NOT_LOGGED_IN".into())
}

/// Liest `code` und `state` aus einem `multilink://auth?...`-Link.
pub fn parse_callback(link: &str) -> Option<(String, Option<String>)> {
    let u = url::Url::parse(link).ok()?;
    let mut code = None;
    let mut state = None;
    for (k, v) in u.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.to_string()),
            "state" => state = Some(v.to_string()),
            _ => {}
        }
    }
    code.map(|c| (c, state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruecksprung_wird_gelesen() {
        let (c, s) = parse_callback("multilink://auth?code=abc123&state=xyz").unwrap();
        assert_eq!(c, "abc123");
        assert_eq!(s.as_deref(), Some("xyz"));
        assert!(parse_callback("multilink://auth?state=1").is_none());
    }

    #[test]
    fn state_ist_zufaellig() {
        let a = new_state();
        assert_eq!(a.len(), 32);
        assert_ne!(a, new_state());
    }
}
