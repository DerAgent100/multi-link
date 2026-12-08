//! Tauri-Befehle für die Server-Verwaltung.

use super::server::{self, backup, install, net, process, ServerDef};
use super::{instances, launch, loaders, modpacks, root};
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, String>;

#[derive(Serialize)]
pub struct ServerInfo {
    #[serde(flatten)]
    pub def: ServerDef,
    /// stopped | starting | online | sleeping
    pub status: String,
    pub players: Vec<String>,
    pub since: i64,
    pub eula: bool,
}

fn info(app: &AppHandle, def: ServerDef) -> ServerInfo {
    let st = app.state::<AppState>();
    let r = root(&st.settings());
    let run = st.mc.servers.running.lock().unwrap().get(&def.id).cloned();
    let (status, players, since) = match &run {
        Some(x) => (
            if x.ready.load(std::sync::atomic::Ordering::SeqCst) { "online" } else { "starting" },
            x.players.lock().unwrap().iter().cloned().collect(),
            x.started,
        ),
        None if process::sleeping(app, &def.id) => ("sleeping", vec![], 0),
        None => ("stopped", vec![], 0),
    };
    ServerInfo { eula: process::eula_ok(&r, &def.id), status: status.into(), players, since, def }
}

fn rootp(app: &AppHandle) -> std::path::PathBuf {
    root(&app.state::<AppState>().settings())
}

fn prog_key(id: &str) -> String {
    format!("srv:{id}")
}

#[tauri::command]
pub fn srv_list(app: AppHandle) -> Vec<ServerInfo> {
    server::list(&rootp(&app)).into_iter().map(|d| info(&app, d)).collect()
}

async fn run_install(app: AppHandle, mut def: ServerDef, accept_eula: bool, pack: Option<(String, String)>) {
    let r = rootp(&app);
    let http = app.state::<AppState>().mc.http.clone();
    let key = prog_key(&def.id);
    let (app2, key2) = (app.clone(), key.clone());
    let report = move |s: &str, d: usize, t: usize, m: &str| launch::emit_progress(&app2, &key2, s, d, t, m);
    let res = async {
        install::install(&http, &r, &mut def, accept_eula, &report).await?;
        if let Some((project, version)) = pack {
            let (zip, _, _, _) = modpacks::fetch_mrpack(&http, &r, &project, &version).await?;
            let rep2 = |d: usize, t: usize, m: &str| report("pack", d, t, m);
            modpacks::apply_mrpack(&http, &zip, &server::dir(&r, &def.id), "server", &rep2).await?;
        }
        Ok::<_, String>(())
    }
    .await;
    match res {
        Ok(()) => {
            launch::emit_progress(&app, &key, "ready", 1, 1, "");
            process::arm(&app, &def.id);
        }
        Err(e) => launch::emit_progress(&app, &key, "error", 0, 0, &e),
    }
}

#[tauri::command]
pub fn srv_create(app: AppHandle, name: String, mc_version: String, loader: String, loader_version: String, ram_mb: u32, port: u16, accept_eula: bool) -> Res<ServerDef> {
    if !["fabric", "forge", "neoforge"].contains(&loader.as_str()) {
        return Err("Server gibt es mit Fabric, Forge oder NeoForge.".into());
    }
    let r = rootp(&app);
    let name = if name.trim().is_empty() { format!("Server {mc_version}") } else { name.trim().to_string() };
    let def = ServerDef {
        id: server::unique_id(&r, &name),
        name,
        mc_version,
        loader,
        loader_version,
        ram_mb: ram_mb.clamp(1024, 65536),
        port: if port == 0 { 25565 } else { port },
        created: chrono::Utc::now().timestamp(),
        ..Default::default()
    };
    server::save(&r, &def)?;
    tauri::async_runtime::spawn(run_install(app, def.clone(), accept_eula, None));
    Ok(def)
}

/// Modrinth-Modpack als Server aufsetzen (Server-Dateien des Packs).
#[tauri::command]
pub async fn srv_create_from_pack(app: AppHandle, project: String, version: String, accept_eula: bool) -> Res<ServerDef> {
    let r = rootp(&app);
    let http = app.state::<AppState>().mc.http.clone();
    let (zip, title, vid, _) = modpacks::fetch_mrpack(&http, &r, &project, &version).await?;
    let f = std::fs::File::open(&zip).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut z.by_name("modrinth.index.json").map_err(|e| e.to_string())?, &mut text).map_err(|e| e.to_string())?;
    let index: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let (mc, loader, lv) = modpacks::mrpack_loader(&index["dependencies"]);
    if !["fabric", "forge", "neoforge"].contains(&loader.as_str()) {
        return Err(format!("Dieses Modpack nutzt {loader} – Server gibt es mit Fabric, Forge oder NeoForge."));
    }
    let def = ServerDef {
        id: server::unique_id(&r, &title),
        name: title,
        mc_version: mc,
        loader,
        loader_version: lv,
        ram_mb: app.state::<AppState>().settings().mc_ram_mb.max(6144),
        origin: format!("modrinth:{project}:{vid}"),
        color: "#d9783e".into(),
        created: chrono::Utc::now().timestamp(),
        ..Default::default()
    };
    server::save(&r, &def)?;
    tauri::async_runtime::spawn(run_install(app, def.clone(), accept_eula, Some((project, vid))));
    Ok(def)
}

#[derive(Deserialize)]
pub struct ServerPatch {
    pub name: Option<String>,
    pub ram_mb: Option<u32>,
    pub port: Option<u16>,
    pub auto_start: Option<bool>,
    pub auto_stop_minutes: Option<u32>,
    pub backup_minutes: Option<u32>,
    pub backup_keep: Option<u32>,
    pub upnp: Option<bool>,
}

#[tauri::command]
pub fn srv_update(app: AppHandle, id: String, patch: ServerPatch) -> Res<ServerDef> {
    let r = rootp(&app);
    let mut d = server::load(&r, &id).ok_or("Server nicht gefunden")?;
    if let Some(n) = patch.name.filter(|n| !n.trim().is_empty()) { d.name = n.trim().into(); }
    if let Some(v) = patch.ram_mb { d.ram_mb = v.clamp(1024, 65536); }
    if let Some(v) = patch.port.filter(|p| *p >= 1024) {
        d.port = v;
        let mut p = BTreeMap::new();
        p.insert("server-port".to_string(), v.to_string());
        server::write_properties(&server::dir(&r, &id).join("server.properties"), &p)?;
    }
    if let Some(v) = patch.auto_start { d.auto_start = v; }
    if let Some(v) = patch.auto_stop_minutes { d.auto_stop_minutes = v.min(1440); }
    if let Some(v) = patch.backup_minutes { d.backup_minutes = v.min(1440); }
    if let Some(v) = patch.backup_keep { d.backup_keep = v.clamp(1, 100); }
    if let Some(v) = patch.upnp { d.upnp = v; }
    server::save(&r, &d)?;
    if d.auto_start { process::arm(&app, &id); } else { process::disarm(&app, &id); }
    Ok(d)
}

#[tauri::command]
pub fn srv_delete(app: AppHandle, id: String) -> Res<()> {
    if app.state::<AppState>().mc.servers.running.lock().unwrap().contains_key(&id) {
        return Err("Server läuft noch".into());
    }
    process::disarm(&app, &id);
    let r = rootp(&app);
    server::load(&r, &id).ok_or("Server nicht gefunden")?;
    std::fs::remove_dir_all(server::path(&r, &id)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn srv_reinstall(app: AppHandle, id: String) -> Res<()> {
    let r = rootp(&app);
    let d = server::load(&r, &id).ok_or("Server nicht gefunden")?;
    let eula = process::eula_ok(&r, &id);
    tauri::async_runtime::spawn(run_install(app, d, eula, None));
    Ok(())
}

#[tauri::command]
pub fn srv_accept_eula(app: AppHandle, id: String) -> Res<()> {
    let r = rootp(&app);
    server::load(&r, &id).ok_or("Server nicht gefunden")?;
    std::fs::write(server::dir(&r, &id).join("eula.txt"), "# Zugestimmt in Multi Link (https://aka.ms/MinecraftEULA)\neula=true\n").map_err(|e| e.to_string())?;
    process::arm(&app, &id);
    Ok(())
}

/// Server starten; vorher fehlende Mods automatisch nachladen.
#[tauri::command]
pub async fn srv_start(app: AppHandle, id: String) -> Res<()> {
    let r = rootp(&app);
    let t = server::target(&r, &id)?;
    launch::emit_progress(&app, &prog_key(&id), "deps", 0, 1, "");
    let http = app.state::<AppState>().mc.http.clone();
    let key = crate::secrets::get("curseforge_api_key");
    let rep = super::deps::ensure(&http, key.as_deref(), &t, &[]).await;
    launch::emit_deps(&app, &prog_key(&id), &rep, false);
    launch::emit_progress(&app, &prog_key(&id), "ready", 1, 1, "");
    process::start(&app, &id)
}
#[tauri::command]
pub fn srv_stop(app: AppHandle, id: String) -> Res<()> { process::stop(&app, &id) }
#[tauri::command]
pub fn srv_kill(app: AppHandle, id: String) -> Res<()> { process::kill(&app, &id) }
#[tauri::command]
pub fn srv_send(app: AppHandle, id: String, cmd: String) -> Res<()> { process::send(&app, &id, &cmd) }

#[tauri::command]
pub fn srv_log(state: State<AppState>, id: String) -> Vec<String> {
    state.mc.logs.lock().unwrap().get(&process::log_key(&id)).map(|b| b.iter().cloned().collect()).unwrap_or_default()
}

#[tauri::command]
pub fn srv_properties(app: AppHandle, id: String) -> BTreeMap<String, String> {
    let r = rootp(&app);
    if !instances::valid_id(&id) { return BTreeMap::new(); }
    server::read_properties(&server::dir(&r, &id).join("server.properties"))
}

#[tauri::command]
pub fn srv_save_properties(app: AppHandle, id: String, values: BTreeMap<String, String>) -> Res<()> {
    let r = rootp(&app);
    let mut d = server::load(&r, &id).ok_or("Server nicht gefunden")?;
    server::write_properties(&server::dir(&r, &id).join("server.properties"), &values)?;
    if let Some(p) = values.get("server-port").and_then(|p| p.parse().ok()) {
        d.port = p;
        server::save(&r, &d)?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Players { pub online: Vec<String>, pub ops: Vec<String>, pub whitelist: Vec<String>, pub banned: Vec<String> }

#[tauri::command]
pub fn srv_players(app: AppHandle, id: String) -> Players {
    let r = rootp(&app);
    let online = app.state::<AppState>().mc.servers.running.lock().unwrap().get(&id).map(|x| x.players.lock().unwrap().iter().cloned().collect()).unwrap_or_default();
    Players {
        online,
        ops: server::player_list(&r, &id, "ops.json"),
        whitelist: server::player_list(&r, &id, "whitelist.json"),
        banned: server::player_list(&r, &id, "banned-players.json"),
    }
}

#[derive(Serialize)]
pub struct Stats { pub cpu: f32, pub ram_mb: u64 }

#[tauri::command]
pub async fn srv_stats(app: AppHandle, id: String) -> Res<Stats> {
    let pid = app.state::<AppState>().mc.servers.running.lock().unwrap().get(&id).map(|x| x.pid).ok_or("Server läuft nicht")?;
    let (cpu, ram_mb) = tauri::async_runtime::spawn_blocking(move || process::stats(pid)).await.map_err(|e| e.to_string())?;
    Ok(Stats { cpu, ram_mb })
}

#[tauri::command]
pub fn srv_worlds(app: AppHandle, id: String) -> Vec<server::World> {
    if !instances::valid_id(&id) { return vec![]; }
    server::worlds(&rootp(&app), &id)
}

fn must_be_stopped(app: &AppHandle, id: &str) -> Res<()> {
    if app.state::<AppState>().mc.servers.running.lock().unwrap().contains_key(id) {
        return Err("Bitte den Server zuerst stoppen.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn srv_set_world(app: AppHandle, id: String, name: String) -> Res<()> {
    must_be_stopped(&app, &id)?;
    if !server::valid_world_name(&name) { return Err("Ungültiger Name".into()); }
    let mut p = BTreeMap::new();
    p.insert("level-name".to_string(), name);
    server::write_properties(&server::dir(&rootp(&app), &id).join("server.properties"), &p)
}

#[tauri::command]
pub fn srv_delete_world(app: AppHandle, id: String, name: String) -> Res<()> {
    must_be_stopped(&app, &id)?;
    if !server::valid_world_name(&name) { return Err("Ungültiger Name".into()); }
    let r = rootp(&app);
    let p = server::dir(&r, &id).join(&name);
    if !p.join("level.dat").exists() { return Err("Welt nicht gefunden".into()); }
    let d = server::load(&r, &id).ok_or("Server nicht gefunden")?;
    backup::create(&r, &id, &name, "vor-loeschen", d.backup_keep)?;
    std::fs::remove_dir_all(p).map_err(|e| e.to_string())
}

/// Welt aus einer Instanz (Einzelspieler) auf den Server kopieren.
#[tauri::command]
pub fn srv_import_world(app: AppHandle, id: String, instance: String, save: String) -> Res<String> {
    must_be_stopped(&app, &id)?;
    if !instances::valid_id(&instance) || !server::valid_world_name(&save) { return Err("Ungültige Angabe".into()); }
    let r = rootp(&app);
    let src = instances::game_dir(&r, &instance).join("saves").join(&save);
    if !src.join("level.dat").exists() { return Err("Welt nicht gefunden".into()); }
    let mut name = save.clone();
    let mut n = 2;
    while server::dir(&r, &id).join(&name).exists() {
        name = format!("{save}-{n}");
        n += 1;
    }
    server::copy_dir(&src, &server::dir(&r, &id).join(&name))?;
    Ok(name)
}

#[tauri::command]
pub fn srv_backups(app: AppHandle, id: String) -> Vec<backup::Backup> {
    if !instances::valid_id(&id) { return vec![]; }
    backup::list(&rootp(&app), &id)
}

#[tauri::command]
pub async fn srv_backup_now(app: AppHandle, id: String) -> Res<backup::Backup> {
    let r = rootp(&app);
    let d = server::load(&r, &id).ok_or("Server nicht gefunden")?;
    let running = app.state::<AppState>().mc.servers.running.lock().unwrap().contains_key(&id);
    if running {
        let _ = process::send(&app, &id, "save-off");
        let _ = process::send(&app, &id, "save-all flush");
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    }
    let world = server::level_name(&r, &id);
    let res = tauri::async_runtime::spawn_blocking(move || backup::create(&r, &id, &world, "manuell", d.backup_keep))
        .await
        .map_err(|e| e.to_string())?;
    if running {
        let _ = process::send(&app, &d.id, "save-on");
    }
    res
}

#[tauri::command]
pub fn srv_restore(app: AppHandle, id: String, file: String) -> Res<()> {
    must_be_stopped(&app, &id)?;
    let r = rootp(&app);
    let world = server::level_name(&r, &id);
    backup::restore(&r, &id, &file, &world)
}

#[tauri::command]
pub fn srv_delete_backup(app: AppHandle, id: String, file: String) -> Res<()> {
    if file.contains(['/', '\\']) || file.contains("..") || !file.ends_with(".zip") { return Err("Ungültige Datei".into()); }
    std::fs::remove_file(backup::dir(&rootp(&app), &id).join(file)).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct NetInfo { pub lan: String, pub port: u16 }

#[tauri::command]
pub fn srv_net(app: AppHandle, id: String) -> Res<NetInfo> {
    let d = server::load(&rootp(&app), &id).ok_or("Server nicht gefunden")?;
    Ok(NetInfo { lan: net::lan_ip().map(|i| i.to_string()).unwrap_or_default(), port: d.port })
}

/// Portfreigabe jetzt versuchen; liefert die Internet-Adresse.
#[tauri::command]
pub async fn srv_upnp(app: AppHandle, id: String) -> Res<String> {
    let d = server::load(&rootp(&app), &id).ok_or("Server nicht gefunden")?;
    tauri::async_runtime::spawn_blocking(move || net::upnp_open(d.port).map(|i| i.to_string())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn srv_open_folder(app: AppHandle, id: String) -> Res<()> {
    let r = rootp(&app);
    server::load(&r, &id).ok_or("Server nicht gefunden")?;
    app.opener().open_path(server::dir(&r, &id).to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn srv_loader_versions(state: State<'_, AppState>, loader: String, mc: String) -> Res<Vec<String>> {
    loaders::list(&state.mc.http, &loader, &mc).await
}

/// Beim Programmstart: Auto-Start-Wächter für alle Server einschalten.
pub fn arm_all(app: &AppHandle) {
    for d in server::list(&rootp(app)) {
        process::arm(app, &d.id);
    }
}
