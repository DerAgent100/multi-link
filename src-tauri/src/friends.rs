//! Freunde: Online-Status über die kostenlose Steam-Web-API
//! (eigener Steam-API-Schlüssel und SteamID64 nötig).

use crate::{notify, secrets, state::AppState, state::SteamFriend};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub async fn refresh(app: &AppHandle) -> Result<Vec<SteamFriend>, String> {
    let st = app.state::<AppState>();
    let settings = st.settings();
    let key = secrets::get("steam_api_key").ok_or("Kein Steam-API-Schlüssel hinterlegt")?;
    if settings.steam_id.trim().is_empty() {
        return Err("Keine SteamID hinterlegt".into());
    }
    let list: Value = st
        .http
        .get(format!(
            "https://api.steampowered.com/ISteamUser/GetFriendList/v1/?key={key}&steamid={}&relationship=friend",
            settings.steam_id.trim()
        ))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|_| "Freundesliste nicht lesbar (Profil privat?)".to_string())?;
    let ids: Vec<String> = list["friendslist"]["friends"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|f| f["steamid"].as_str().map(String::from))
        .collect();

    let mut friends = vec![];
    for chunk in ids.chunks(100) {
        let v: Value = st
            .http
            .get(format!(
                "https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/?key={key}&steamids={}",
                chunk.join(",")
            ))
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        for p in v["response"]["players"].as_array().cloned().unwrap_or_default() {
            let state = p["personastate"].as_i64().unwrap_or(0);
            friends.push(SteamFriend {
                steamid: p["steamid"].as_str().unwrap_or_default().into(),
                name: p["personaname"].as_str().unwrap_or_default().into(),
                avatar: p["avatarmedium"].as_str().unwrap_or_default().into(),
                online: state > 0,
                state,
                game: p["gameextrainfo"].as_str().unwrap_or_default().into(),
            });
        }
    }
    friends.sort_by(|a, b| b.online.cmp(&a.online).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));

    // Benachrichtigung, wenn jemand online kommt
    let before: HashMap<String, bool> = st
        .steam_friends
        .read()
        .unwrap()
        .iter()
        .map(|f| (f.steamid.clone(), f.online))
        .collect();
    if settings.notify_friend_online && !before.is_empty() {
        for f in friends.iter().filter(|f| f.online && before.get(&f.steamid) == Some(&false)) {
            let body = if f.game.is_empty() { String::new() } else { f.game.clone() };
            let title = if settings.language == "en" {
                format!("{} is online", f.name)
            } else {
                format!("{} ist jetzt online", f.name)
            };
            notify::send(app, &title, &body);
        }
    }
    *st.steam_friends.write().unwrap() = friends.clone();
    Ok(friends)
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(8)).await;
        loop {
            let _ = refresh(&app).await;
            tokio::time::sleep(Duration::from_secs(120)).await;
        }
    });
}
