//! Microsoft-Anmeldung für Minecraft (Gerätecode-Verfahren, öffentlicher Azure-Client).
//! Ablauf: Microsoft → Xbox Live → XSTS → Minecraft-Dienste → Profil.
//! Das Refresh-Token liegt im Windows-Anmeldeinformationsspeicher, nie in Dateien.

use crate::secrets;
use serde::Serialize;
use serde_json::{json, Value};

const DEVICE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";

/// Azure-App-ID: Einstellung oder beim Bauen eingesetzt (MC_CLIENT_ID).
pub fn client_id(setting: &str) -> Option<String> {
    let s = setting.trim();
    if !s.is_empty() {
        return Some(s.to_string());
    }
    option_env!("MC_CLIENT_ID").map(str::to_string).filter(|s| !s.is_empty())
}

pub fn secret_name(uuid: &str) -> String {
    format!("mc_refresh_{uuid}")
}

#[derive(Clone, Debug, Serialize)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(skip)]
    pub device_code: String,
    #[serde(skip)]
    pub interval: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Profile {
    pub uuid: String,
    pub name: String,
    pub access_token: String,
    pub xuid: String,
    /// Gültig bis (Unix-Sekunden)
    pub expires: i64,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub async fn start_device(http: &reqwest::Client, client: &str) -> Result<DeviceCode, String> {
    let r = http
        .post(DEVICE)
        .form(&[("client_id", client), ("scope", SCOPE)])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    if let Some(err) = v["error_description"].as_str() {
        return Err(format!("Microsoft: {}", err.lines().next().unwrap_or(err)));
    }
    Ok(DeviceCode {
        user_code: v["user_code"].as_str().ok_or("Kein Code erhalten")?.into(),
        verification_uri: v["verification_uri"].as_str().unwrap_or("https://www.microsoft.com/link").into(),
        expires_in: v["expires_in"].as_u64().unwrap_or(900),
        device_code: v["device_code"].as_str().unwrap_or_default().into(),
        interval: v["interval"].as_u64().unwrap_or(5).max(2),
    })
}

/// Wartet, bis der Nutzer den Code eingegeben hat; liefert das Microsoft-Refresh- und Access-Token.
pub async fn poll_device(http: &reqwest::Client, client: &str, dc: &DeviceCode) -> Result<(String, String), String> {
    let deadline = now() + dc.expires_in as i64;
    let mut interval = dc.interval;
    while now() < deadline {
        tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
        let r = http
            .post(TOKEN)
            .form(&[
                ("client_id", client),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", dc.device_code.as_str()),
            ])
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        match v["error"].as_str() {
            None => {
                let access = v["access_token"].as_str().ok_or("Kein Zugangstoken")?.to_string();
                let refresh = v["refresh_token"].as_str().ok_or("Kein Refresh-Token")?.to_string();
                return Ok((access, refresh));
            }
            Some("authorization_pending") => {}
            Some("slow_down") => interval += 5,
            Some("authorization_declined") => return Err("Anmeldung abgelehnt".into()),
            Some("expired_token") => break,
            Some(e) => return Err(format!("Microsoft: {e}")),
        }
    }
    Err("Der Code ist abgelaufen. Bitte erneut anmelden.".into())
}

/// Mit Refresh-Token ein neues Microsoft-Token holen (das neue Refresh-Token ersetzt das alte).
pub async fn refresh_ms(http: &reqwest::Client, client: &str, refresh: &str) -> Result<(String, String), String> {
    let r = http
        .post(TOKEN)
        .form(&[("client_id", client), ("grant_type", "refresh_token"), ("refresh_token", refresh), ("scope", SCOPE)])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    if v["error"].is_string() {
        return Err("Die Anmeldung ist abgelaufen. Bitte das Konto neu anmelden.".into());
    }
    Ok((
        v["access_token"].as_str().ok_or("Kein Zugangstoken")?.into(),
        v["refresh_token"].as_str().unwrap_or(refresh).into(),
    ))
}

/// Microsoft-Token → Minecraft-Profil mit Zugangstoken.
pub async fn minecraft_login(http: &reqwest::Client, ms_access: &str) -> Result<Profile, String> {
    // Xbox Live
    let xbl: Value = http
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .header("Accept", "application/json")
        .json(&json!({
            "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}")},
            "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| format!("Xbox Live: {e}"))?;
    let xbl_token = xbl["Token"].as_str().ok_or("Xbox-Live-Anmeldung fehlgeschlagen")?;

    // XSTS
    let r = http
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .header("Accept", "application/json")
        .json(&json!({
            "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl_token]},
            "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let xsts: Value = r.json().await.map_err(|e| format!("XSTS: {e}"))?;
    if let Some(code) = xsts["XErr"].as_u64() {
        return Err(match code {
            2148916233 => "Dieses Microsoft-Konto hat noch kein Xbox-Profil. Einmal auf xbox.com anmelden und es anlegen.".into(),
            2148916235 => "Xbox Live ist in deinem Land nicht verfügbar.".into(),
            2148916236 | 2148916237 => "Für dieses Konto ist eine Altersbestätigung nötig (Südkorea).".into(),
            2148916238 => "Kinderkonto: Ein Erwachsener muss das Konto zu einer Microsoft-Familie hinzufügen.".into(),
            c => format!("Xbox-Anmeldung abgelehnt (Fehler {c})."),
        });
    }
    let xsts_token = xsts["Token"].as_str().ok_or("XSTS-Anmeldung fehlgeschlagen")?;
    let uhs = xsts["DisplayClaims"]["xui"][0]["uhs"].as_str().ok_or("XSTS ohne Nutzerkennung")?;
    let xuid = xsts["DisplayClaims"]["xui"][0]["xid"].as_str().unwrap_or_default().to_string();

    // Minecraft
    let r = http
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&json!({"identityToken": format!("XBL3.0 x={uhs};{xsts_token}")}))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if r.status().as_u16() == 403 {
        return Err("Minecraft lehnt die Anmeldung über diese App ab. Die Azure-App braucht noch die Freigabe von Mojang (siehe Anleitung in der README).".into());
    }
    let mc: Value = r.json().await.map_err(|e| format!("Minecraft: {e}"))?;
    let token = mc["access_token"].as_str().ok_or("Minecraft-Anmeldung fehlgeschlagen")?.to_string();
    let expires = now() + mc["expires_in"].as_i64().unwrap_or(86400) - 300;

    let r = http
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if r.status().as_u16() == 404 {
        return Err("Dieses Microsoft-Konto besitzt Minecraft: Java Edition nicht.".into());
    }
    let p: Value = r.json().await.map_err(|e| e.to_string())?;
    Ok(Profile {
        uuid: p["id"].as_str().ok_or("Profil ohne ID")?.into(),
        name: p["name"].as_str().unwrap_or("Spieler").into(),
        access_token: token,
        xuid,
        expires,
    })
}

/// Gültiges Profil für ein gespeichertes Konto holen (erneuert die Anmeldung über das Refresh-Token).
pub async fn profile_for(http: &reqwest::Client, client: &str, uuid: &str) -> Result<Profile, String> {
    let name = secret_name(uuid);
    let refresh = secrets::get(&name).ok_or("Konto ist nicht mehr angemeldet. Bitte neu anmelden.")?;
    let (access, new_refresh) = refresh_ms(http, client, &refresh).await?;
    if new_refresh != refresh {
        secrets::set_raw(&name, &new_refresh)?;
    }
    minecraft_login(http, &access).await
}
