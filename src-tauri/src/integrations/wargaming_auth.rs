//! Offizieller Wargaming-Login (World of Tanks): Anmeldung im Browser auf der Wargaming-Seite,
//! Rückleitung an einen kurz geöffneten lokalen Port (127.0.0.1) – das Zugangstoken verlässt
//! den Rechner nicht. Token im Windows-Anmeldeinformationsspeicher, Verlängern und Abmelden.

use crate::secrets;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

pub const TOKEN: &str = "wot_access_token";
/// Gültigkeit beim Anmelden/Verlängern: 14 Tage (Höchstwert bei Wargaming)
const LIFETIME: i64 = 14 * 86400;

pub fn host(region: &str) -> &'static str {
    match region {
        "na" | "com" => "https://api.worldoftanks.com",
        "asia" => "https://api.worldoftanks.asia",
        _ => "https://api.worldoftanks.eu",
    }
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Login {
    pub account_id: i64,
    pub nickname: String,
    pub expires_at: i64,
}

/// Ergebnis der Rückleitung auswerten (Abfrage-Teil der Adresse).
pub fn parse_callback(query: &str, expected_state: &str) -> Result<(Login, String), String> {
    let mut map = std::collections::HashMap::new();
    for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
        map.insert(k.to_string(), v.to_string());
    }
    if map.get("s").map(String::as_str) != Some(expected_state) {
        return Err("Ungültige Rückmeldung (Sicherheitsprüfung fehlgeschlagen)".into());
    }
    match map.get("status").map(String::as_str) {
        Some("ok") => {
            let token = map.get("access_token").cloned().filter(|t| !t.is_empty()).ok_or("Kein Zugangstoken erhalten")?;
            Ok((
                Login {
                    account_id: map.get("account_id").and_then(|x| x.parse().ok()).ok_or("Keine Konto-ID erhalten")?,
                    nickname: map.get("nickname").cloned().unwrap_or_default(),
                    expires_at: map.get("expires_at").and_then(|x| x.parse().ok()).unwrap_or(now() + LIFETIME),
                },
                token,
            ))
        }
        _ => {
            let msg = map.get("message").cloned().unwrap_or_else(|| "Anmeldung abgebrochen".into());
            Err(match msg.as_str() {
                "AUTH_CANCEL" => "Anmeldung abgebrochen".into(),
                "AUTH_EXPIRED" => "Die Anmeldung hat zu lange gedauert. Bitte erneut versuchen.".into(),
                "AUTH_ERROR" => "Wargaming meldet einen Anmeldefehler.".into(),
                other => format!("Wargaming: {other}"),
            })
        }
    }
}

const PAGE: &str = "<!doctype html><meta charset=utf-8><title>Multi Link</title><body style=\"background:#0b0d17;color:#d8dcf0;font-family:Segoe UI,sans-serif;display:grid;place-items:center;height:100vh;margin:0\"><div style=\"text-align:center\"><h2 style=\"color:#22d3ee\">MULTI LINK</h2><p>{MSG}</p><p style=\"color:#9aa0c8\">Du kannst dieses Fenster jetzt schließen.</p></div>";

/// Anmeldung starten: Browser öffnen und auf die Rückleitung warten (bis 5 Minuten).
/// `open`: öffnet die Adresse im Browser.
pub async fn login(app_id: &str, region: &str, open: impl FnOnce(&str) -> Result<(), String>) -> Result<(Login, String), String> {
    let server = tiny_http::Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = server.server_addr().to_ip().map(|a| a.port()).ok_or("Kein lokaler Port")?;
    let mut rnd = [0u8; 16];
    getrandom::fill(&mut rnd).map_err(|e| e.to_string())?;
    let state: String = rnd.iter().map(|b| format!("{b:02x}")).collect();
    let redirect = format!("http://127.0.0.1:{port}/wot?s={state}");
    let url = format!(
        "{}/wot/auth/login/?application_id={}&redirect_uri={}&expires_at={}&display=page",
        host(region),
        enc(app_id),
        enc(&redirect),
        now() + LIFETIME
    );
    open(&url)?;
    let st = state.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(300);
        while std::time::Instant::now() < deadline {
            let Ok(Some(req)) = server.recv_timeout(Duration::from_secs(1)) else { continue };
            let raw = req.url().to_string();
            if !raw.starts_with("/wot") {
                let _ = req.respond(tiny_http::Response::empty(404));
                continue;
            }
            let query = raw.split_once('?').map(|(_, q)| q).unwrap_or("");
            let res = parse_callback(query, &st);
            let msg = match &res {
                Ok((l, _)) => format!("Angemeldet als <b>{}</b>.", l.nickname.replace(['<', '>', '&'], "")),
                Err(e) => e.replace(['<', '>', '&'], ""),
            };
            let header: tiny_http::Header = "Content-Type: text/html; charset=utf-8".parse().unwrap();
            let _ = req.respond(tiny_http::Response::from_string(PAGE.replace("{MSG}", &msg)).with_header(header));
            return res;
        }
        Err("Keine Anmeldung innerhalb von 5 Minuten.".into())
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn post(http: &reqwest::Client, url: String, form: &[(&str, String)]) -> Result<Value, String> {
    let v: Value = http.post(url).form(form).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    if v["status"] != "ok" {
        return Err(v["error"]["message"].as_str().unwrap_or("Wargaming-API-Fehler").to_string());
    }
    Ok(v["data"].clone())
}

/// Token verlängern (liefert neues Token und Ablauf).
pub async fn prolongate(http: &reqwest::Client, app_id: &str, region: &str, token: &str) -> Result<(String, i64), String> {
    let d = post(
        http,
        format!("{}/wot/auth/prolongate/", host(region)),
        &[("application_id", app_id.into()), ("access_token", token.into()), ("expires_at", (now() + LIFETIME).to_string())],
    )
    .await?;
    Ok((d["access_token"].as_str().ok_or("Kein Token")?.to_string(), d["expires_at"].as_i64().unwrap_or(now() + LIFETIME)))
}

/// Bei Wargaming abmelden (Token ungültig machen) und lokal löschen.
pub async fn logout(http: &reqwest::Client, app_id: &str, region: &str) {
    if let Some(token) = secrets::get(TOKEN) {
        let _ = post(http, format!("{}/wot/auth/logout/", host(region)), &[("application_id", app_id.into()), ("access_token", token)]).await;
    }
    let _ = secrets::set_raw(TOKEN, "");
}

/// Läuft das Token in den nächsten 3 Tagen ab?
pub fn needs_prolong(expires_at: i64) -> bool {
    expires_at > 0 && expires_at - now() < 3 * 86400
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rueckleitung() {
        let (l, t) = parse_callback("s=abc&status=ok&access_token=tok123&nickname=Tankfahrer_2&account_id=500123&expires_at=1800000000", "abc").unwrap();
        assert_eq!((l.account_id, l.nickname.as_str(), l.expires_at, t.as_str()), (500123, "Tankfahrer_2", 1800000000, "tok123"));
        assert!(parse_callback("s=falsch&status=ok&access_token=x&account_id=1", "abc").is_err());
        assert_eq!(parse_callback("s=abc&status=error&message=AUTH_CANCEL&code=401", "abc").unwrap_err(), "Anmeldung abgebrochen");
    }

    #[test]
    fn verlaengern() {
        assert!(needs_prolong(now() + 86400));
        assert!(!needs_prolong(now() + 10 * 86400));
        assert!(!needs_prolong(0));
    }

    /// Echter lokaler Rücksprung (ohne Wargaming): simuliert den Browser
    #[test]
    fn lokaler_port() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let r = rt.block_on(login("APPID", "eu", |url| {
            let redirect = url::Url::parse(url).unwrap().query_pairs().find(|(k, _)| k == "redirect_uri").unwrap().1.to_string();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                use std::io::{Read, Write};
                let u = url::Url::parse(&format!("{redirect}&status=ok&access_token=T&nickname=N&account_id=7&expires_at=1900000000")).unwrap();
                let mut s = std::net::TcpStream::connect(("127.0.0.1", u.port().unwrap())).unwrap();
                write!(s, "GET {}?{} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n", u.path(), u.query().unwrap()).unwrap();
                let mut out = String::new();
                let _ = s.read_to_string(&mut out);
            });
            Ok(())
        }));
        let (l, t) = r.unwrap();
        assert_eq!((l.account_id, t.as_str()), (7, "T"));
    }
}
