//! Befehle, die die Oberfläche aufrufen kann.

use crate::integrations::{bungie, vrchat, wargaming};
use crate::{db, detect, friends, games, games::GAMES, hotkeys, news, overlay, secrets, settings::Settings, settings::WidgetPos, state::AppState};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, String>;

// ---------- Einstellungen ----------

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Res<Vec<String>> {
    state.with_db(|c| db::save_settings(c, &settings)).map_err(|e| e.to_string())?;
    *state.settings.write().unwrap() = settings.clone();
    *state.destiny.client_id_setting.write().unwrap() = settings.bungie_client_id.clone();

    let auto = app.autolaunch();
    let _ = if settings.autostart { auto.enable() } else { auto.disable() };
    if settings.vrchat_osc {
        vrchat::start(app.clone(), state.vrc.clone());
    }
    let errors = hotkeys::register_from_settings(&app);
    let _ = app.emit("settings-changed", &settings);
    Ok(errors)
}

#[tauri::command]
pub fn set_secret(name: String, value: String) -> Res<()> {
    secrets::set(&name, &value)
}

#[tauri::command]
pub fn secret_status() -> HashMap<String, bool> {
    secrets::NAMES.iter().map(|n| (n.to_string(), secrets::get(n).is_some())).collect()
}

// ---------- Spiele ----------

#[derive(Serialize)]
pub struct GameInfo {
    id: String,
    name: String,
    color: String,
    installed: bool,
    source: Option<String>,
    /// "steam" | "url" (anderer Launcher) | "exe" | "dir"
    launch_kind: Option<String>,
    running: bool,
    enabled: bool,
    stats: String,
    playtime_total: i64,
    playtime_today: i64,
}

fn game_list(state: &AppState) -> Vec<GameInfo> {
    let settings = state.settings();
    let live = state.live();
    let now = db::now();
    let today = db::local_day_start(0);
    let mc_instances = crate::minecraft::instances::list(&crate::minecraft::root(&settings)).len();
    state.with_db(|c| {
        let installed = db::installed_all(c);
        GAMES
            .iter()
            .map(|g| {
                let inst = installed.iter().find(|i| i.game == g.id);
                GameInfo {
                    id: g.id.into(),
                    name: g.name.into(),
                    color: g.color.into(),
                    installed: inst.is_some() || (g.id == "minecraft" && mc_instances > 0),
                    source: if g.id == "minecraft" { Some("Multi Link".into()) } else { inst.map(|i| i.source.clone()) },
                    launch_kind: inst.map(|i| {
                        if i.launch.starts_with("steam://") { "steam" }
                        else if i.launch.contains("://") { "url" }
                        else if std::path::Path::new(&i.launch).is_dir() { "dir" }
                        else { "exe" }
                    }.to_string()),
                    running: live.running.as_deref() == Some(g.id),
                    enabled: settings.game_enabled(g.id),
                    stats: g.stats.into(),
                    playtime_total: db::playtime(c, Some(g.id), 0, now),
                    playtime_today: db::playtime(c, Some(g.id), today, now),
                }
            })
            .collect()
    })
}

#[tauri::command]
pub fn list_games(state: State<AppState>) -> Vec<GameInfo> {
    game_list(&state)
}

#[tauri::command]
pub fn scan_games(state: State<AppState>) -> Vec<GameInfo> {
    let found = detect::scan(&state.settings());
    state.with_db(|c| db::installed_replace(c, &found)).ok();
    game_list(&state)
}

#[tauri::command]
pub fn launch_game(app: AppHandle, state: State<AppState>, id: String) -> Res<()> {
    if id == "minecraft" {
        // zuletzt gespielte Instanz starten
        let r = crate::minecraft::root(&state.settings());
        let last = crate::minecraft::instances::list(&r).into_iter().next().ok_or("Noch keine Minecraft-Instanz angelegt")?;
        tauri::async_runtime::spawn(async move {
            let _ = crate::minecraft::launch::launch(app, last.id, String::new()).await;
        });
        return Ok(());
    }
    let launch = state
        .with_db(|c| db::installed_all(c))
        .into_iter()
        .find(|i| i.game == id)
        .map(|i| i.launch)
        .ok_or("Spiel nicht installiert oder nicht gefunden")?;
    let opts = state.settings().launch_options.get(&id).map(|o| o.trim().to_string()).unwrap_or_default();
    if launch.contains("://") {
        let url = with_launch_options(&launch, &opts);
        app.opener().open_url(&url, None::<&str>).map_err(|e| e.to_string())
    } else {
        let path = std::path::Path::new(&launch);
        if path.is_dir() {
            return app.opener().open_path(&launch, None::<&str>).map_err(|e| e.to_string());
        }
        std::process::Command::new(path)
            .args(split_args(&opts))
            .current_dir(path.parent().unwrap_or(path))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// Steam-Start-Link um Startoptionen ergänzen (`steam://run/<id>//<optionen>/`).
/// Andere Launcher-Links (Epic, EA) nehmen keine Optionen an und bleiben unverändert.
fn with_launch_options(launch: &str, opts: &str) -> String {
    match launch.strip_prefix("steam://rungameid/") {
        Some(appid) if !opts.is_empty() => {
            let enc: String = url::form_urlencoded::byte_serialize(opts.as_bytes()).collect();
            format!("steam://run/{appid}//{}/", enc.replace('+', "%20"))
        }
        _ => launch.to_string(),
    }
}

/// Startoptionen wie in einer Kommandozeile zerlegen ("..." hält Leerzeichen zusammen).
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut quoted, mut any) = (false, false);
    for ch in s.chars() {
        match ch {
            '"' => { quoted = !quoted; any = true; }
            c if c.is_whitespace() && !quoted => {
                if any { out.push(std::mem::take(&mut cur)); any = false; }
            }
            c => { cur.push(c); any = true; }
        }
    }
    if any { out.push(cur); }
    out
}

#[cfg(test)]
mod launch_tests {
    use super::{split_args, with_launch_options};

    #[test]
    fn startoptionen() {
        assert_eq!(split_args(r#"-novid +fps_max 144 -dev "C:\a b""#), vec!["-novid", "+fps_max", "144", "-dev", "C:\\a b"]);
        assert!(split_args("   ").is_empty());
        assert_eq!(with_launch_options("steam://rungameid/1172470", "-novid +fps_max 0"), "steam://run/1172470//-novid%20%2Bfps_max%200/");
        assert_eq!(with_launch_options("steam://rungameid/1172470", ""), "steam://rungameid/1172470");
        assert_eq!(with_launch_options("com.epicgames.launcher://apps/x?action=launch", "-a"), "com.epicgames.launcher://apps/x?action=launch");
    }
}

#[tauri::command]
pub fn live_status(state: State<AppState>) -> crate::state::Live {
    state.live()
}

#[tauri::command]
pub fn playtime_days(state: State<AppState>, days: i64) -> Vec<db::DayPlay> {
    state.with_db(|c| db::playtime_days(c, days.clamp(1, 60)))
}

// ---------- Statistiken ----------

#[tauri::command]
pub fn get_stats(state: State<AppState>, game: String) -> Option<Value> {
    state.with_db(|c| db::snapshot_latest(c, &game))
}

#[tauri::command]
pub fn stats_history(state: State<AppState>, game: String) -> Vec<Value> {
    state.with_db(|c| db::snapshot_history(c, &game, 120))
}

#[tauri::command]
pub async fn refresh_stats(state: State<'_, AppState>, game: String) -> Res<Value> {
    let s = state.settings();
    let def = games::get(&game).ok_or("Unbekanntes Spiel")?;
    let data = match def.stats {
        "bungie" => {
            let key = secrets::get("bungie_api_key").ok_or("NO_KEY:bungie_api_key")?;
            if s.bungie_name.is_empty() {
                return Err("NO_ACCOUNT".into());
            }
            bungie::destiny2_stats(&state.http, &key, &s.bungie_name).await?
        }
        "bungie_d1" => {
            let key = secrets::get("bungie_api_key").ok_or("NO_KEY:bungie_api_key")?;
            if s.d1_name.is_empty() {
                return Err("NO_ACCOUNT".into());
            }
            bungie::destiny1_stats(&state.http, &key, &s.d1_name, s.d1_platform).await?
        }
        "wargaming" => {
            let key = secrets::get("wargaming_app_id").ok_or("NO_KEY:wargaming_app_id")?;
            if s.wot_nickname.is_empty() && s.wot_account_id == 0 {
                return Err("NO_ACCOUNT".into());
            }
            wargaming::wot_stats(&state.http, &key, &s.wot_nickname, &s.wot_region, s.wot_account_id).await?
        }
        _ => return Err("NO_STATS".into()),
    };
    state.with_db(|c| db::snapshot_add(c, &game, &data)).map_err(|e| e.to_string())?;
    Ok(data)
}

#[tauri::command]
pub async fn get_matches(state: State<'_, AppState>, game: String) -> Res<Vec<Value>> {
    if game != "destiny2" {
        return Ok(vec![]);
    }
    let s = state.settings();
    let key = secrets::get("bungie_api_key").ok_or("NO_KEY:bungie_api_key")?;
    if s.bungie_name.is_empty() {
        return Err("NO_ACCOUNT".into());
    }
    bungie::destiny2_matches(&state.http, &key, &s.bungie_name).await
}

// ---------- News ----------

#[tauri::command]
pub fn get_news(state: State<AppState>, game: Option<String>, limit: Option<i64>) -> Vec<db::NewsItem> {
    state.with_db(|c| db::news_list(c, game.as_deref(), limit.unwrap_or(30)))
}

#[tauri::command]
pub async fn refresh_news(app: AppHandle) -> Res<usize> {
    news::refresh(&app).await
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Res<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Nur Web-Links erlaubt".into());
    }
    app.opener().open_url(&url, None::<&str>).map_err(|e| e.to_string())
}

/// Externe Werkzeug-Seite in eigenem App-Fenster öffnen (für Seiten, die keine Einbettung erlauben).
#[tauri::command]
pub async fn open_tool_window(app: AppHandle, url: String, title: String) -> Res<()> {
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
    const ALLOWED: &[&str] = &["wotlytics.com", "gaijin.net", "warthunder.com", "chunkbase.com", "minecraft.wiki", "namemc.com", "planetminecraft.com"];
    let parsed = url::Url::parse(&url).map_err(|e| e.to_string())?;
    let host = parsed.host_str().unwrap_or_default();
    if parsed.scheme() != "https" || !ALLOWED.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))) {
        return Err("Seite nicht erlaubt".into());
    }
    if let Some(w) = app.get_webview_window("tool") {
        w.navigate(parsed).map_err(|e| e.to_string())?;
        let _ = w.set_title(&title);
        let _ = w.unminimize();
        let _ = w.set_focus();
        return Ok(());
    }
    let w = WebviewWindowBuilder::new(&app, "tool", WebviewUrl::External(parsed))
        .title(&title)
        .inner_size(1280.0, 860.0)
        .min_inner_size(800.0, 600.0)
        .center()
        .additional_browser_args(&overlay::browser_args(&app))
        .build()
        .map_err(|e| e.to_string())?;
    crate::adblock::install(&w);
    Ok(())
}

// ---------- Freunde ----------

#[tauri::command]
pub fn list_friends(state: State<AppState>) -> Value {
    json!({
        "local": state.with_db(|c| db::friends_all(c)),
        "steam": *state.steam_friends.read().unwrap(),
    })
}

#[tauri::command]
pub fn save_friend(state: State<AppState>, friend: db::Friend) -> Res<i64> {
    if friend.name.trim().is_empty() {
        return Err("Name fehlt".into());
    }
    state.with_db(|c| db::friend_save(c, &friend)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_friend(state: State<AppState>, id: i64) -> Res<()> {
    state.with_db(|c| db::friend_delete(c, id)).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn refresh_steam_friends(app: AppHandle) -> Res<Vec<crate::state::SteamFriend>> {
    friends::refresh(&app).await
}

// ---------- Overlay ----------

#[tauri::command]
pub fn overlay_toggle(app: AppHandle) {
    overlay::toggle(&app);
}

#[tauri::command]
pub fn overlay_set_edit(app: AppHandle, on: bool) {
    overlay::set_edit(&app, on);
}

#[tauri::command]
pub fn restart_app(app: AppHandle) {
    app.restart();
}

#[tauri::command]
pub fn overlay_is_edit(state: State<AppState>) -> bool {
    state.overlay_edit.load(std::sync::atomic::Ordering::SeqCst)
}

#[tauri::command]
pub fn save_widget(state: State<AppState>, id: String, pos: WidgetPos) -> Res<()> {
    let mut s = state.settings();
    s.overlay_widgets.insert(id, pos);
    state.with_db(|c| db::save_settings(c, &s)).map_err(|e| e.to_string())?;
    *state.settings.write().unwrap() = s;
    Ok(())
}

// ---------- VRChat ----------

#[tauri::command]
pub fn vrchat_status(state: State<AppState>) -> vrchat::VrcInfo {
    state.vrc.snapshot()
}

#[tauri::command]
pub fn vrchat_chatbox(state: State<AppState>, text: String) -> Res<()> {
    vrchat::send_chatbox(&state.vrc, &text)
}

// ---------- Daten & Updates ----------

#[tauri::command]
pub fn data_info(state: State<AppState>) -> Value {
    let size = std::fs::metadata(&state.db_path).map(|m| m.len()).unwrap_or(0);
    json!({"path": state.db_path.to_string_lossy(), "size": size})
}

#[tauri::command]
pub fn cleanup_now(state: State<AppState>) {
    let days = state.settings().history_days;
    state.with_db(|c| db::cleanup(c, days));
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Res<Option<String>> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| u.version))
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Res<()> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| e.to_string())?;
    if let Some(u) = updater.check().await.map_err(|e| e.to_string())? {
        u.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
        app.restart();
    }
    Ok(())
}

// ---------- Wargaming-Login (World of Tanks) ----------

#[derive(Serialize)]
pub struct WotAccount {
    pub logged_in: bool,
    pub account_id: i64,
    pub nickname: String,
    pub region: String,
    pub expires_at: i64,
    pub app_id_set: bool,
}

fn wot_account_of(s: &Settings) -> WotAccount {
    WotAccount {
        logged_in: s.wot_account_id > 0 && secrets::get(crate::integrations::wargaming_auth::TOKEN).is_some(),
        account_id: s.wot_account_id,
        nickname: s.wot_nickname.clone(),
        region: s.wot_region.clone(),
        expires_at: s.wot_token_expires,
        app_id_set: secrets::get("wargaming_app_id").is_some(),
    }
}

fn store_settings(app: &AppHandle, f: impl FnOnce(&mut Settings)) -> Res<Settings> {
    let st = app.state::<AppState>();
    let mut s = st.settings();
    f(&mut s);
    st.with_db(|c| db::save_settings(c, &s)).map_err(|e| e.to_string())?;
    *st.settings.write().unwrap() = s.clone();
    let _ = app.emit("settings-changed", &s);
    Ok(s)
}

/// Konto-Status; verlängert die Anmeldung, wenn sie bald abläuft.
#[tauri::command]
pub async fn wot_account(app: AppHandle) -> Res<WotAccount> {
    use crate::integrations::wargaming_auth as wa;
    let st = app.state::<AppState>();
    let s = st.settings();
    if s.wot_account_id > 0 && wa::needs_prolong(s.wot_token_expires) {
        if let (Some(key), Some(token)) = (secrets::get("wargaming_app_id"), secrets::get(wa::TOKEN)) {
            if let Ok((t, exp)) = wa::prolongate(&st.http, &key, &s.wot_region, &token).await {
                secrets::set_raw(wa::TOKEN, &t)?;
                store_settings(&app, |x| x.wot_token_expires = exp)?;
            }
        }
    }
    Ok(wot_account_of(&app.state::<AppState>().settings()))
}

/// Anmeldung über die Wargaming-Seite (öffnet den Browser, wartet auf die Rückleitung).
#[tauri::command]
pub async fn wot_login(app: AppHandle, region: String) -> Res<WotAccount> {
    use crate::integrations::wargaming_auth as wa;
    let key = secrets::get("wargaming_app_id").ok_or("NO_KEY:wargaming_app_id")?;
    let region = if ["eu", "na", "asia"].contains(&region.as_str()) { region } else { "eu".into() };
    let app2 = app.clone();
    let http = app.state::<AppState>().http.clone();
    let (login, token) = wa::login(&http, &key, &region, move |url| app2.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())).await?;
    secrets::set_raw(wa::TOKEN, &token)?;
    let s = store_settings(&app, |x| {
        x.wot_account_id = login.account_id;
        x.wot_nickname = login.nickname.clone();
        x.wot_region = region.clone();
        x.wot_token_expires = login.expires_at;
    })?;
    overlay::show_main(&app);
    Ok(wot_account_of(&s))
}

#[tauri::command]
pub async fn wot_logout(app: AppHandle) -> Res<WotAccount> {
    use crate::integrations::wargaming_auth as wa;
    let st = app.state::<AppState>();
    let s = st.settings();
    if let Some(key) = secrets::get("wargaming_app_id") {
        wa::logout(&st.http, &key, &s.wot_region).await;
    } else {
        let _ = secrets::set_raw(wa::TOKEN, "");
    }
    let s = store_settings(&app, |x| {
        x.wot_account_id = 0;
        x.wot_token_expires = 0;
    })?;
    Ok(wot_account_of(&s))
}
