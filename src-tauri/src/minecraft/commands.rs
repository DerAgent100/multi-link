//! Tauri-Befehle für den Minecraft-Bereich.

use super::{auth, content, instances, launch, loaders, root, versions};
use crate::settings::{McAccount, Settings};
use crate::{db, state::AppState};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, String>;

#[derive(Serialize)]
pub struct Overview {
    pub root: String,
    pub instances: Vec<instances::Instance>,
    pub accounts: Vec<McAccount>,
    pub active: String,
    pub client_id_set: bool,
    pub running: Vec<String>,
    /// Startzeit pro laufender Instanz
    pub running_since: std::collections::HashMap<String, i64>,
    /// Offizieller Minecraft Launcher installiert?
    pub official: bool,
    /// Tatsächliche Startart: official | multilink
    pub launch_via: String,
}

fn store(app: &AppHandle, f: impl FnOnce(&mut Settings)) -> Res<Settings> {
    let st = app.state::<AppState>();
    let mut s = st.settings();
    f(&mut s);
    st.with_db(|c| db::save_settings(c, &s)).map_err(|e| e.to_string())?;
    *st.settings.write().unwrap() = s.clone();
    let _ = app.emit("settings-changed", &s);
    Ok(s)
}

#[tauri::command]
pub fn mc_overview(state: State<AppState>) -> Overview {
    let s = state.settings();
    let r = root(&s);
    // Sperre nur einmal nehmen und sofort wieder lösen (zweimal im selben Ausdruck = Verklemmung)
    let (running, running_since) = {
        let run = state.mc.running.lock().unwrap();
        (run.keys().cloned().collect(), run.iter().map(|(k, v)| (k.clone(), v.started)).collect())
    };
    Overview {
        root: r.to_string_lossy().to_string(),
        instances: instances::list(&r),
        accounts: s.mc_accounts.clone(),
        active: s.mc_active_account.clone(),
        client_id_set: auth::client_id(&s.mc_client_id).is_some(),
        running,
        running_since,
        official: super::official::available(),
        launch_via: match s.mc_launch_via.as_str() {
            "official" => "official",
            "multilink" => "multilink",
            _ if auth::client_id(&s.mc_client_id).is_some() && !s.mc_active_account.is_empty() => "multilink",
            _ => "official",
        }
        .into(),
    }
}

#[tauri::command]
pub async fn mc_versions(state: State<'_, AppState>, snapshots: bool) -> Res<Vec<versions::VersionEntry>> {
    let all = versions::list(&state.mc.http).await?;
    Ok(all.into_iter().filter(|v| v.kind == "release" || (snapshots && v.kind == "snapshot")).collect())
}

#[tauri::command]
pub async fn mc_loader_versions(state: State<'_, AppState>, loader: String, mc: String) -> Res<Vec<String>> {
    loaders::list(&state.mc.http, &loader, &mc).await
}

#[tauri::command]
pub async fn mc_create_instance(
    app: AppHandle,
    name: String,
    mc_version: String,
    loader: String,
    loader_version: String,
) -> Res<instances::Instance> {
    if !loaders::LOADERS.contains(&loader.as_str()) {
        return Err("Unbekannter Loader".into());
    }
    let st = app.state::<AppState>();
    let s = st.settings();
    let r = root(&s);
    let name = if name.trim().is_empty() { format!("{} {mc_version}", loader) } else { name.trim().to_string() };
    let colors = ["#6fbf3f", "#d9783e", "#5aa9ff", "#c4a5ff", "#e8c36a", "#4fd1c5", "#f472b6"];
    let inst = instances::Instance {
        id: instances::unique_id(&r, &name),
        color: colors[instances::list(&r).len() % colors.len()].into(),
        name,
        mc_version,
        loader,
        loader_version,
        ram_mb: s.mc_ram_mb.max(1024),
        created: chrono::Utc::now().timestamp(),
        ..Default::default()
    };
    instances::save(&r, &inst)?;
    // Dateien gleich im Hintergrund laden, damit der erste Start schnell geht
    let (app2, mut i2) = (app.clone(), inst.clone());
    tauri::async_runtime::spawn(async move {
        if let Err(e) = launch::prepare(&app2, &mut i2).await {
            launch::emit_progress(&app2, &i2.id, "error", 0, 0, &e);
        } else {
            launch::emit_progress(&app2, &i2.id, "ready", 1, 1, "");
        }
    });
    Ok(inst)
}

#[tauri::command]
pub async fn mc_install(app: AppHandle, id: String) -> Res<()> {
    let r = root(&app.state::<AppState>().settings());
    let mut inst = instances::load(&r, &id).ok_or("Instanz nicht gefunden")?;
    match launch::prepare(&app, &mut inst).await {
        Ok(_) => {
            launch::emit_progress(&app, &id, "ready", 1, 1, "");
            Ok(())
        }
        Err(e) => {
            launch::emit_progress(&app, &id, "error", 0, 0, &e);
            Err(e)
        }
    }
}

#[derive(serde::Deserialize)]
pub struct InstancePatch {
    pub name: Option<String>,
    pub ram_mb: Option<u32>,
    pub java_args: Option<String>,
    pub color: Option<String>,
}

#[tauri::command]
pub fn mc_update_instance(state: State<AppState>, id: String, patch: InstancePatch) -> Res<instances::Instance> {
    let r = root(&state.settings());
    let mut i = instances::load(&r, &id).ok_or("Instanz nicht gefunden")?;
    if let Some(n) = patch.name.filter(|n| !n.trim().is_empty()) {
        i.name = n.trim().to_string();
    }
    if let Some(ram) = patch.ram_mb {
        i.ram_mb = ram.clamp(512, 65536);
    }
    if let Some(a) = patch.java_args {
        i.java_args = a.trim().to_string();
    }
    if let Some(c) = patch.color {
        i.color = c;
    }
    instances::save(&r, &i)?;
    Ok(i)
}

#[tauri::command]
pub fn mc_delete_instance(state: State<AppState>, id: String) -> Res<()> {
    if state.mc.running.lock().unwrap().contains_key(&id) {
        return Err("Die Instanz läuft noch".into());
    }
    let r = root(&state.settings());
    if !instances::valid_id(&id) || instances::load(&r, &id).is_none() {
        return Err("Instanz nicht gefunden".into());
    }
    std::fs::remove_dir_all(instances::path(&r, &id)).map_err(|e| e.to_string())
}

/// Inhalte eines Ziels (`instance:<id>` oder `server:<id>`) mit Herkunft.
#[tauri::command]
pub fn mc_content(app: AppHandle, target: String, kind: String) -> Res<Vec<instances::ContentFile>> {
    let t = resolve_target(&app, &target)?;
    let tracked = content::load_tracked(&t);
    let mut list = instances::content_in(&t.dir, &kind);
    for f in &mut list {
        if let Some(tr) = content::lookup(&tracked, &kind, &f.file) {
            f.title = tr.title.clone();
            f.icon = tr.icon.clone();
            f.source = tr.source.clone();
            f.version = tr.version_name.clone();
        }
    }
    Ok(list)
}

#[tauri::command]
pub fn mc_toggle_content(app: AppHandle, target: String, kind: String, file: String, enabled: bool) -> Res<String> {
    let t = resolve_target(&app, &target)?;
    instances::toggle_in(&t.dir, &kind, &file, enabled)
}

#[tauri::command]
pub fn mc_open_folder(app: AppHandle, id: String, sub: String) -> Res<()> {
    let r = root(&app.state::<AppState>().settings());
    let mut p = if id.is_empty() { r } else {
        if !instances::valid_id(&id) {
            return Err("Ungültige Instanz".into());
        }
        instances::game_dir(&r, &id)
    };
    if let Some(s) = instances::content_dir(&sub) {
        p = p.join(s);
    }
    std::fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn mc_launch(app: AppHandle, id: String, account: String) -> Res<()> {
    launch::launch(app, id, account).await
}

/// Warten auf den Start im offiziellen Launcher abbrechen.
#[tauri::command]
pub fn mc_cancel_wait(app: AppHandle, state: State<AppState>, id: String) {
    state.mc.watching.lock().unwrap().remove(&id);
    launch::emit_progress(&app, &id, "ready", 1, 1, "");
}

#[tauri::command]
pub fn mc_kill(app: AppHandle, id: String) -> Res<()> {
    launch::kill(&app, &id)
}

#[tauri::command]
pub fn mc_log(state: State<AppState>, id: String) -> Vec<String> {
    state.mc.logs.lock().unwrap().get(&id).map(|b| b.iter().cloned().collect()).unwrap_or_default()
}

/// Multi Link zeigen und die Instanz auswählen (z. B. aus dem Log-Fenster).
#[tauri::command]
pub fn mc_show_in_app(app: AppHandle, id: String) {
    let existed = app.get_webview_window("main").is_some();
    crate::overlay::show_main(&app);
    std::thread::spawn(move || {
        // ein frisch erzeugtes Hauptfenster braucht einen Moment, bis es zuhört
        std::thread::sleep(std::time::Duration::from_millis(if existed { 50 } else { 1500 }));
        let _ = app.emit("mc-select", serde_json::json!({ "id": id }));
    });
}

#[tauri::command]
pub fn mc_open_log_window(app: AppHandle, id: String) {
    launch::open_log_window(&app, &id);
}

/// Log auf mclo.gs hochladen (nur auf Knopfdruck). Liefert die Adresse.
#[tauri::command]
pub async fn mc_upload_log(state: State<'_, AppState>, id: String) -> Res<String> {
    let text = state.mc.logs.lock().unwrap().get(&id).map(|b| b.iter().cloned().collect::<Vec<_>>().join("\n")).unwrap_or_default();
    if text.is_empty() {
        return Err("Das Log ist leer".into());
    }
    let r = state
        .mc
        .http
        .post("https://api.mclo.gs/1/log")
        .form(&[("content", text)])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = r.json().await.map_err(|e| e.to_string())?;
    v["url"].as_str().map(str::to_string).ok_or_else(|| v["error"].as_str().unwrap_or("Hochladen fehlgeschlagen").to_string())
}

// ---------- Konten ----------

/// Gerätecode-Anmeldung starten. Ergebnis kommt als Ereignis `mc-login` {ok, error, name}.
#[tauri::command]
pub async fn mc_login_start(app: AppHandle) -> Res<auth::DeviceCode> {
    let st = app.state::<AppState>();
    let client = auth::client_id(&st.settings().mc_client_id)
        .ok_or("Keine Azure-App-ID eingetragen (Minecraft › Einstellungen).")?;
    let http = st.mc.http.clone();
    let dc = auth::start_device(&http, &client).await?;
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    *st.mc.login_cancel.lock().unwrap() = Some(tx);
    let (app2, dc2) = (app.clone(), dc.clone());
    tauri::async_runtime::spawn(async move {
        let flow = async {
            let (access, refresh) = auth::poll_device(&http, &client, &dc2).await?;
            let p = auth::minecraft_login(&http, &access).await?;
            crate::secrets::set_raw(&auth::secret_name(&p.uuid), &refresh)?;
            app2.state::<AppState>().mc.tokens.lock().unwrap().insert(p.uuid.clone(), (p.access_token.clone(), p.expires));
            let (uuid, name) = (p.uuid.clone(), p.name.clone());
            store(&app2, |s| {
                s.mc_accounts.retain(|a| a.uuid != uuid);
                s.mc_accounts.push(McAccount { uuid: uuid.clone(), name: name.clone() });
                s.mc_active_account = uuid.clone();
            })?;
            Ok::<_, String>(p.name)
        };
        let res = match futures_util::future::select(Box::pin(flow), rx).await {
            futures_util::future::Either::Left((r, _)) => r,
            futures_util::future::Either::Right(_) => Err("abgebrochen".to_string()),
        };
        let _ = app2.emit(
            "mc-login",
            match res {
                Ok(name) => serde_json::json!({ "ok": true, "name": name }),
                Err(e) => serde_json::json!({ "ok": false, "error": e }),
            },
        );
    });
    let _ = app.opener().open_url(&dc.verification_uri, None::<&str>);
    Ok(dc)
}

#[tauri::command]
pub fn mc_login_cancel(state: State<AppState>) {
    if let Some(tx) = state.mc.login_cancel.lock().unwrap().take() {
        let _ = tx.send(());
    }
}

#[tauri::command]
pub fn mc_remove_account(app: AppHandle, uuid: String) -> Res<()> {
    let _ = crate::secrets::set_raw(&auth::secret_name(&uuid), "");
    app.state::<AppState>().mc.tokens.lock().unwrap().remove(&uuid);
    store(&app, |s| {
        s.mc_accounts.retain(|a| a.uuid != uuid);
        if s.mc_active_account == uuid {
            s.mc_active_account = s.mc_accounts.first().map(|a| a.uuid.clone()).unwrap_or_default();
        }
    })?;
    Ok(())
}

#[tauri::command]
pub fn mc_set_active(app: AppHandle, uuid: String) -> Res<()> {
    store(&app, |s| {
        if s.mc_accounts.iter().any(|a| a.uuid == uuid) {
            s.mc_active_account = uuid.clone();
        }
    })?;
    Ok(())
}

// ---------- Inhalte, Modpacks, Import ----------

fn cf_key() -> Option<String> {
    crate::secrets::get("curseforge_api_key")
}

/// Ziel auflösen: `instance:<id>` oder `server:<id>`
pub fn resolve_target(app: &AppHandle, target: &str) -> Res<content::Target> {
    let r = root(&app.state::<AppState>().settings());
    if let Some(id) = target.strip_prefix("instance:") {
        let inst = instances::load(&r, id).ok_or("Instanz nicht gefunden")?;
        return Ok(content::instance_target(&r, &inst));
    }
    if let Some(id) = target.strip_prefix("server:") {
        return super::server::target(&r, id);
    }
    Err("Unbekanntes Ziel".into())
}

#[derive(Serialize)]
pub struct SearchResult {
    pub hits: Vec<content::Hit>,
    pub total: u64,
    pub notes: Vec<String>,
}

#[tauri::command]
pub async fn mc_search(state: State<'_, AppState>, query: content::Query) -> Res<SearchResult> {
    let key = cf_key();
    let (hits, total, notes) = content::search(&state.mc.http, key.as_deref(), &query).await?;
    Ok(SearchResult { hits, total, notes })
}

#[tauri::command]
pub fn mc_tracked(app: AppHandle, target: String) -> Res<Vec<content::Tracked>> {
    Ok(content::load_tracked(&resolve_target(&app, &target)?))
}

#[tauri::command]
pub async fn mc_install_content(app: AppHandle, target: String, source: String, project: String, kind: String) -> Res<content::InstallResult> {
    let t = resolve_target(&app, &target)?;
    let http = app.state::<AppState>().mc.http.clone();
    let key = cf_key();
    content::install(&http, key.as_deref(), &t, &source, &project, &kind).await
}

#[tauri::command]
pub async fn mc_check_updates(app: AppHandle, target: String) -> Res<Vec<content::Update>> {
    let t = resolve_target(&app, &target)?;
    let st = app.state::<AppState>();
    let key = cf_key();
    let ups = content::check_updates(&st.mc.http, key.as_deref(), &t).await?;
    st.mc.updates.lock().unwrap().insert(target, ups.clone());
    Ok(ups)
}

#[derive(Serialize)]
pub struct UpdateResult {
    pub updated: usize,
    pub manual: Vec<content::Manual>,
    pub errors: Vec<String>,
}

/// Gefundene Updates einspielen (`files` leer = alle).
#[tauri::command]
pub async fn mc_apply_updates(app: AppHandle, target: String, files: Vec<String>) -> Res<UpdateResult> {
    let t = resolve_target(&app, &target)?;
    let st = app.state::<AppState>();
    let list: Vec<content::Update> = st.mc.updates.lock().unwrap().get(&target).cloned().unwrap_or_default();
    let mut res = UpdateResult { updated: 0, manual: vec![], errors: vec![] };
    for u in list.iter().filter(|u| files.is_empty() || files.contains(&u.file)) {
        match content::apply_update(&st.mc.http, &t, u).await {
            Ok(None) => res.updated += 1,
            Ok(Some(m)) => res.manual.push(m),
            Err(e) => res.errors.push(format!("{}: {e}", u.title)),
        }
    }
    st.mc.updates.lock().unwrap().remove(&target);
    Ok(res)
}

#[tauri::command]
pub fn mc_remove_content(app: AppHandle, target: String, kind: String, file: String) -> Res<()> {
    content::remove(&resolve_target(&app, &target)?, &kind, &file)
}

#[derive(Serialize)]
pub struct PackResult {
    pub instance: instances::Instance,
    pub manual: Vec<content::Manual>,
}

/// Modpack als neue Instanz installieren; danach werden die Spieldateien im Hintergrund geladen.
#[tauri::command]
pub async fn mc_install_modpack(app: AppHandle, source: String, project: String, version: String) -> Res<PackResult> {
    let st = app.state::<AppState>();
    let s = st.settings();
    let r = root(&s);
    let http = st.mc.http.clone();
    let tmp_id = format!("pack-{project}");
    let app2 = app.clone();
    let report = move |d: usize, t: usize, m: &str| launch::emit_progress(&app2, &tmp_id, "pack", d, t, m);
    let (inst, manual) = if source == "curseforge" {
        let key = cf_key().ok_or("Für CurseForge fehlt der API-Schlüssel (Minecraft › Einstellungen).")?;
        super::modpacks::install_curseforge(&http, &key, &r, &project, &version, s.mc_ram_mb, &report).await?
    } else {
        (super::modpacks::install_modrinth(&http, &r, &project, &version, s.mc_ram_mb, &report).await?, vec![])
    };
    launch::emit_progress(&app, &format!("pack-{project}"), "ready", 1, 1, "");
    let (app3, mut i3) = (app.clone(), inst.clone());
    tauri::async_runtime::spawn(async move {
        match launch::prepare(&app3, &mut i3).await {
            Ok(_) => launch::emit_progress(&app3, &i3.id, "ready", 1, 1, ""),
            Err(e) => launch::emit_progress(&app3, &i3.id, "error", 0, 0, &e),
        }
    });
    Ok(PackResult { instance: inst, manual })
}

/// Dateien, die der Nutzer bei CurseForge selbst laden muss (aus der Modpack-Installation).
#[tauri::command]
pub fn mc_manual_list(state: State<AppState>, id: String) -> Vec<content::Manual> {
    let r = root(&state.settings());
    if !instances::valid_id(&id) {
        return vec![];
    }
    let p = instances::path(&r, &id).join("manual.json");
    let list: Vec<serde_json::Value> = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mods = instances::game_dir(&r, &id).join("mods");
    list.into_iter()
        .filter(|m| !mods.join(m["filename"].as_str().unwrap_or("-")).exists())
        .map(|m| content::Manual {
            title: m["title"].as_str().unwrap_or_default().into(),
            url: m["url"].as_str().unwrap_or_default().into(),
            filename: m["filename"].as_str().unwrap_or_default().into(),
        })
        .collect()
}

#[tauri::command]
pub fn mc_importable() -> Vec<super::import::Importable> {
    super::import::list()
}

#[tauri::command]
pub async fn mc_import(app: AppHandle, path: String) -> Res<instances::Instance> {
    let item = super::import::list().into_iter().find(|i| i.path == path).ok_or("Quelle nicht gefunden")?;
    let st = app.state::<AppState>();
    let s = st.settings();
    let r = root(&s);
    let app2 = app.clone();
    let key = format!("import-{}", instances::slug(&item.name));
    let k2 = key.clone();
    let inst = tauri::async_runtime::spawn_blocking(move || {
        super::import::import(&r, &item, s.mc_ram_mb, &|d, t| launch::emit_progress(&app2, &k2, "import", d, t, ""))
    })
    .await
    .map_err(|e| e.to_string())??;
    launch::emit_progress(&app, &key, "ready", 1, 1, "");
    let (app3, mut i3) = (app.clone(), inst.clone());
    tauri::async_runtime::spawn(async move {
        match launch::prepare(&app3, &mut i3).await {
            Ok(_) => launch::emit_progress(&app3, &i3.id, "ready", 1, 1, ""),
            Err(e) => launch::emit_progress(&app3, &i3.id, "error", 0, 0, &e),
        }
    });
    Ok(inst)
}

/// Fehlende Mods eines Ziels jetzt nachladen (`extra`: zusätzliche IDs, z. B. aus dem Absturz).
#[tauri::command]
pub async fn mc_fetch_missing(app: AppHandle, target: String, extra: Vec<String>) -> Res<super::deps::DepReport> {
    let t = resolve_target(&app, &target)?;
    let http = app.state::<AppState>().mc.http.clone();
    let key = cf_key();
    Ok(super::deps::ensure(&http, key.as_deref(), &t, &extra).await)
}
