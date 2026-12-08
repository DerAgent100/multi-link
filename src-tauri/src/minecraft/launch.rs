//! Instanz vorbereiten (Version, Bibliotheken, Assets, Java, Loader) und starten,
//! Live-Log weiterreichen, beim Beenden Spielzeit buchen und Abstürze auswerten.

use super::download::{self, Dl};
use super::{auth, crash, instances, java, loaders, root, versions, McState};
use crate::state::AppState;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Serialize)]
pub struct Progress {
    pub id: String,
    /// version | libraries | assets | java | loader | natives | starting | done | error
    pub stage: String,
    pub done: usize,
    pub total: usize,
    pub message: String,
}

pub fn emit_progress(app: &AppHandle, id: &str, stage: &str, done: usize, total: usize, message: &str) {
    let _ = app.emit(
        "mc-progress",
        Progress { id: id.into(), stage: stage.into(), done, total, message: message.into() },
    );
}

/// Rückmeldung während der Vorbereitung: (Stufe, fertig, gesamt, Text)
pub type Report<'a> = &'a (dyn Fn(&str, usize, usize, &str) + Send + Sync);

/// Alles herunterladen/installieren, was die Instanz braucht. Liefert das zusammengeführte Versions-JSON.
pub async fn prepare(app: &AppHandle, inst: &mut instances::Instance) -> Result<(Value, PathBuf), String> {
    let st = app.state::<AppState>();
    let mc: Arc<McState> = st.mc.clone();
    let _guard = mc.install_lock.lock().await;
    let root = root(&st.settings());
    let id = inst.id.clone();
    let app2 = app.clone();
    let report = move |stage: &str, d: usize, t: usize, msg: &str| emit_progress(&app2, &id, stage, d, t, msg);
    let r = prepare_core(&mc.http, &root, inst, &report).await?;
    instances::save(&root, inst)?;
    // Fehlende Mods automatisch nachladen
    if inst.loader != "vanilla" {
        report("deps", 0, 1, "");
        let key = crate::secrets::get("curseforge_api_key");
        let rep = super::deps::ensure(&mc.http, key.as_deref(), &super::content::instance_target(&root, inst), &[]).await;
        emit_deps(app, &inst.id, &rep, false);
    }
    Ok(r)
}

/// Ergebnis des Nachladens an die Oberfläche melden (nur wenn etwas passiert ist).
pub fn emit_deps(app: &AppHandle, id: &str, rep: &super::deps::DepReport, after_crash: bool) {
    if after_crash || !rep.installed.is_empty() || !rep.not_found.is_empty() || !rep.manual.is_empty() {
        let _ = app.emit("mc-deps", serde_json::json!({ "id": id, "report": rep, "after_crash": after_crash }));
    }
}

pub async fn prepare_core(
    http: &reqwest::Client,
    root: &Path,
    inst: &mut instances::Instance,
    report: Report<'_>,
) -> Result<(Value, PathBuf), String> {
    let p = |stage: &'static str| move |d: usize, t: usize| report(stage, d, t, "");

    report("version", 0, 1, &inst.mc_version);
    let vanilla = versions::ensure_vanilla(http, root, &inst.mc_version).await?;

    // Java für diese Minecraft-Version (wird auch vom Forge-/NeoForge-Installer gebraucht)
    let comp = java::component(&vanilla);
    report("java", 0, 1, &format!("Java {}", java::major(&vanilla)));
    let javaw = java::ensure(http, root, &comp, p("java")).await?;

    // Vanilla-Dateien zuerst (Installer erwarten sie)
    let (jar, _) = versions::client_jar(root, &vanilla);
    let libs = versions::libraries(root, &vanilla);
    let mut files: Vec<Dl> = libs.iter().map(|l| l.dl.clone()).collect();
    files.push(jar);
    download::fetch_all(http, files, p("libraries")).await?;

    // Loader
    if inst.loader != "vanilla" && !inst.loader.is_empty() {
        report("loader", 0, 1, &format!("{} {}", inst.loader, inst.loader_version));
        if inst.loader_version.is_empty() {
            inst.loader_version = loaders::list(http, &inst.loader, &inst.mc_version)
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| format!("Kein {} für Minecraft {}", inst.loader, inst.mc_version))?;
        }
        inst.version_id =
            loaders::install(http, root, &inst.mc_version, &inst.loader, &inst.loader_version, Some(&javaw)).await?;
    } else {
        inst.version_id = inst.mc_version.clone();
    }

    let merged = versions::merged(root, &inst.version_id)?;
    let libs = versions::libraries(root, &merged);
    download::fetch_all(http, libs.iter().map(|l| l.dl.clone()).collect(), p("libraries")).await?;
    let missing: Vec<String> = libs
        .iter()
        .filter(|l| !l.dl.path.exists())
        .map(|l| l.dl.path.file_name().unwrap_or_default().to_string_lossy().to_string())
        .collect();
    if !missing.is_empty() {
        return Err(format!("Bibliotheken fehlen: {}", missing.join(", ")));
    }

    report("assets", 0, 1, "");
    let (_, objects, _) = versions::assets(http, root, &merged).await?;
    download::fetch_all(http, objects, p("assets")).await?;

    inst.installed = true;
    Ok((merged, javaw))
}

fn extract_natives(libs: &[versions::Lib], dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for l in libs.iter().filter(|l| l.native) {
        let Ok(f) = std::fs::File::open(&l.dl.path) else { continue };
        let Ok(mut z) = zip::ZipArchive::new(f) else { continue };
        for i in 0..z.len() {
            let Ok(mut e) = z.by_index(i) else { continue };
            let name = e.name().to_string();
            if e.is_dir() || name.starts_with("META-INF") {
                continue;
            }
            let lower = name.to_lowercase();
            if !(lower.ends_with(".dll") || lower.ends_with(".so") || lower.ends_with(".dylib")) {
                continue;
            }
            let file = Path::new(&name).file_name().unwrap_or_default().to_owned();
            let target = dir.join(file);
            if target.exists() {
                continue;
            }
            let mut buf = vec![];
            if e.read_to_end(&mut buf).is_ok() {
                let _ = std::fs::write(&target, buf);
            }
        }
    }
    Ok(())
}

/// Argumentliste (Zeichenketten oder Objekte mit Regeln) auswerten.
fn collect(list: &Value) -> Vec<String> {
    let mut out = vec![];
    for a in list.as_array().into_iter().flatten() {
        match a {
            Value::String(s) => out.push(s.clone()),
            Value::Object(_) if versions::rules_allow(a.get("rules")) => match &a["value"] {
                Value::String(s) => out.push(s.clone()),
                Value::Array(v) => out.extend(v.iter().filter_map(Value::as_str).map(str::to_string)),
                _ => {}
            },
            _ => {}
        }
    }
    out
}

pub fn subst(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = s.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${{{k}}}"), v);
    }
    out
}

/// Startbefehl bauen: (JVM-Argumente, Hauptklasse, Spiel-Argumente)
pub fn build_args(
    root: &Path,
    inst: &instances::Instance,
    merged: &Value,
    profile: &auth::Profile,
) -> Result<Vec<String>, String> {
    let game_dir = instances::game_dir(root, &inst.id);
    std::fs::create_dir_all(&game_dir).map_err(|e| e.to_string())?;
    let libs = versions::libraries(root, merged);
    let natives = root.join("natives").join(&inst.version_id);
    extract_natives(&libs, &natives)?;

    let (jar, _) = versions::client_jar(root, merged);
    let mut cp: Vec<String> = vec![];
    for l in libs.iter().filter(|l| l.classpath) {
        let p = l.dl.path.to_string_lossy().to_string();
        if !cp.contains(&p) {
            cp.push(p);
        }
    }
    // Neuere Forge/NeoForge (BootstrapLauncher) bringen das gepatchte Spiel selbst mit –
    // das Vanilla-JAR zusätzlich auf dem Klassenpfad führt zu doppelten Modulen.
    let bootstrap = merged["mainClass"].as_str().is_some_and(|m| m.starts_with("cpw.mods.bootstraplauncher"));
    if !bootstrap {
        cp.push(jar.path.to_string_lossy().to_string());
    }

    let index_id = merged["assetIndex"]["id"].as_str().unwrap_or("legacy").to_string();
    let index: Value = std::fs::read_to_string(root.join("assets").join("indexes").join(format!("{index_id}.json")))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let assets_root = root.join("assets");
    let game_assets = versions::materialize_legacy_assets(root, &index_id, &index, &game_dir).unwrap_or(assets_root.clone());

    let s = |p: &Path| p.to_string_lossy().to_string();
    let vars: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", profile.name.clone()),
        ("version_name", inst.version_id.clone()),
        ("game_directory", s(&game_dir)),
        ("assets_root", s(&assets_root)),
        ("game_assets", s(&game_assets)),
        ("assets_index_name", index_id.clone()),
        ("auth_uuid", profile.uuid.clone()),
        ("auth_access_token", profile.access_token.clone()),
        ("auth_session", format!("token:{}:{}", profile.access_token, profile.uuid)),
        ("auth_xuid", profile.xuid.clone()),
        ("clientid", String::new()),
        ("user_type", "msa".into()),
        ("user_properties", "{}".into()),
        ("version_type", merged["type"].as_str().unwrap_or("release").into()),
        ("natives_directory", s(&natives)),
        ("launcher_name", "MultiLink".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ("classpath", cp.join(";")),
        ("classpath_separator", ";".into()),
        ("library_directory", s(&root.join("libraries"))),
    ]);

    let ram = inst.ram_mb.max(512);
    let mut args = vec![format!("-Xmx{ram}M"), format!("-Xms{}M", (ram / 2).clamp(256, 2048))];
    args.extend(crate::commands::split_args(&inst.java_args));
    let jvm = if merged["arguments"]["jvm"].is_array() {
        collect(&merged["arguments"]["jvm"])
    } else {
        vec!["-Djava.library.path=${natives_directory}".into(), "-cp".into(), "${classpath}".into()]
    };
    args.extend(jvm.iter().map(|a| subst(a, &vars)));
    args.push(merged["mainClass"].as_str().ok_or("Versions-JSON ohne Hauptklasse")?.to_string());
    let game = if merged["arguments"]["game"].is_array() {
        collect(&merged["arguments"]["game"])
    } else {
        merged["minecraftArguments"].as_str().unwrap_or_default().split_whitespace().map(str::to_string).collect()
    };
    args.extend(game.iter().map(|a| subst(a, &vars)));
    Ok(args)
}

/// Instanz starten (bereitet bei Bedarf vor). Läuft im Hintergrund weiter; Ereignisse:
/// `mc-progress`, `mc-log` {id, line}, `mc-started` {id}, `mc-exit` {id, code, crash}.
pub async fn launch(app: AppHandle, id: String, account: String) -> Result<(), String> {
    let st = app.state::<AppState>();
    let mc = st.mc.clone();
    if mc.running.lock().unwrap().contains_key(&id) {
        return Err("Diese Instanz läuft bereits".into());
    }
    let settings = st.settings();
    let root = root(&settings);
    let mut inst = instances::load(&root, &id).ok_or("Instanz nicht gefunden")?;
    let account = if account.is_empty() { settings.mc_active_account.clone() } else { account };

    // Startart: eigene Anmeldung (Azure-App + Konto) oder offizieller Minecraft Launcher
    let own_ready = auth::client_id(&settings.mc_client_id).is_some() && !account.is_empty();
    let via_official = match settings.mc_launch_via.as_str() {
        "official" => true,
        "multilink" => false,
        _ => !own_ready,
    };
    if via_official {
        if !super::official::available() {
            return Err("Weder ein Konto in Multi Link noch der offizielle Minecraft Launcher ist vorhanden.".into());
        }
        let r = async {
            let (merged, _) = prepare(&app, &mut inst).await?;
            super::official::launch(&root, &inst, &merged)
        }
        .await;
        if let Err(e) = r {
            emit_progress(&app, &id, "error", 0, 0, &e);
            return Err(e);
        }
        emit_progress(&app, &id, "waiting_launcher", 0, 1, "");
        watch_official(app.clone(), id.clone(), instances::game_dir(&root, &id));
        return Ok(());
    }

    if account.is_empty() {
        return Err("Bitte zuerst ein Microsoft-Konto hinzufügen (oben in der Minecraft-Spalte).".into());
    }
    let client = auth::client_id(&settings.mc_client_id)
        .ok_or("Keine Azure-App-ID eingetragen (Minecraft › Einstellungen).")?;

    let result = async {
        let (merged, javaw) = prepare(&app, &mut inst).await?;
        emit_progress(&app, &id, "starting", 0, 1, "Anmeldung");
        // Zugangstoken aus dem Zwischenspeicher oder neu holen
        let cached = mc.tokens.lock().unwrap().get(&account).cloned();
        let profile = match cached {
            Some((token, exp)) if exp > chrono::Utc::now().timestamp() => {
                let acc = settings.mc_accounts.iter().find(|a| a.uuid == account).cloned().unwrap_or_default();
                auth::Profile { uuid: account.clone(), name: acc.name, access_token: token, xuid: String::new(), expires: exp }
            }
            _ => {
                let p = auth::profile_for(&mc.http, &client, &account).await?;
                mc.tokens.lock().unwrap().insert(account.clone(), (p.access_token.clone(), p.expires));
                p
            }
        };
        let args = build_args(&root, &inst, &merged, &profile)?;
        Ok::<_, String>((args, javaw))
    }
    .await;

    let (args, javaw) = match result {
        Ok(v) => v,
        Err(e) => {
            emit_progress(&app, &id, "error", 0, 0, &e);
            return Err(e);
        }
    };

    let game_dir = instances::game_dir(&root, &id);
    let mut cmd = std::process::Command::new(&javaw);
    cmd.args(&args)
        .current_dir(&game_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Java konnte nicht starten: {e}"))?;
    let started = chrono::Utc::now().timestamp();
    mc.logs.lock().unwrap().insert(id.clone(), Default::default());
    mc.running.lock().unwrap().insert(id.clone(), super::Running { pid: child.id(), started });
    emit_progress(&app, &id, "done", 1, 1, "");
    let _ = app.emit("mc-started", serde_json::json!({ "id": id }));

    // Ausgabe zeilenweise weiterreichen
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>)]
        .into_iter()
        .flatten()
    {
        let (app, id, mc) = (app.clone(), id.clone(), mc.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                mc.push_log(&id, line.clone());
                let _ = app.emit("mc-log", serde_json::json!({ "id": id, "line": line }));
            }
        });
    }

    // Auf das Ende warten
    let (app2, id2) = (app.clone(), id.clone());
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        std::thread::sleep(std::time::Duration::from_millis(300)); // letzte Zeilen abwarten
        finish(&app2, &id2, started, code, None);
    });

    after_start(&app, &id);
    Ok(())
}

/// Nach dem Start: Log-Fenster öffnen, Multi Link ggf. in den Infobereich.
fn after_start(app: &AppHandle, id: &str) {
    let settings = app.state::<AppState>().settings();
    open_log_window(app, id);
    if settings.mc_hide_on_launch {
        if let Some(w) = app.get_webview_window("main") {
            // im Infobereich: Fenster freigeben; sonst nur verstecken (Schließen würde die App beenden)
            let _ = if settings.close_to_tray { w.close() } else { w.hide() };
        }
    }
}

/// Spielende: Spielzeit buchen, Absturz auswerten, Ereignis senden, Multi Link zurückholen.
/// `extra`: zusätzliche Zeilen für die Auswertung (z. B. Absturzbericht).
fn finish(app: &AppHandle, id: &str, started: i64, code: i32, extra: Option<Vec<String>>) {
    let st = app.state::<AppState>();
    st.mc.running.lock().unwrap().remove(id);
    let ended = chrono::Utc::now().timestamp();
    let root = super::root(&st.settings());
    if let Some(mut i) = instances::load(&root, id) {
        i.last_played = ended;
        i.playtime_secs += (ended - started).max(0);
        let _ = instances::save(&root, &i);
    }
    let crash = if code != 0 {
        let mut lines: Vec<String> = st.mc.logs.lock().unwrap().get(id).map(|b| b.iter().cloned().collect()).unwrap_or_default();
        lines.extend(extra.unwrap_or_default());
        Some(crash::analyze(&lines))
    } else {
        None
    };
    // Absturz wegen fehlender Mods: sofort nachladen
    if let Some(c) = crash.as_ref().filter(|c| c.kind == "missing_dep") {
        if let Some(inst) = instances::load(&root, id) {
            let (app2, id2, extra) = (app.clone(), id.to_string(), c.missing.clone());
            tauri::async_runtime::spawn(async move {
                let st = app2.state::<AppState>();
                let key = crate::secrets::get("curseforge_api_key");
                let t = super::content::instance_target(&super::root(&st.settings()), &inst);
                let rep = super::deps::ensure(&st.mc.http, key.as_deref(), &t, &extra).await;
                emit_deps(&app2, &id2, &rep, true);
            });
        }
    }
    let _ = app.emit("mc-exit", serde_json::json!({ "id": id, "code": code, "crash": crash }));
    if st.settings().mc_hide_on_launch {
        crate::overlay::show_main(app);
    }
}

/// Prozess finden, dessen Name mit `prefix` beginnt und dessen Befehlszeile `--gameDir <game_dir>` enthält.
pub fn find_pid(sys: &mut sysinfo::System, game_dir: &Path, prefix: &str) -> Option<sysinfo::Pid> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cmd(UpdateKind::OnlyIfNotSet));
    sys.processes().iter().find_map(|(p, proc_)| {
        if !proc_.name().to_string_lossy().to_lowercase().starts_with(prefix) {
            return None;
        }
        let cmd: Vec<String> = proc_.cmd().iter().map(|c| c.to_string_lossy().to_string()).collect();
        super::official::cmd_matches(&cmd, game_dir).then_some(*p)
    })
}

/// Start über den offiziellen Launcher: auf das Spiel warten (erkannt am Spielordner in der
/// Befehlszeile), dann `logs/latest.log` mitlesen und das Ende auswerten.
fn watch_official(app: AppHandle, id: String, game_dir: PathBuf) {
    use sysinfo::{Pid, ProcessesToUpdate, System};
    let mc = app.state::<AppState>().mc.clone();
    if !mc.watching.lock().unwrap().insert(id.clone()) {
        return; // wartet schon
    }
    std::thread::spawn(move || {
        let opened = chrono::Utc::now().timestamp();
        let mut sys = System::new();
        // 1) Auf den Spielprozess warten (bis 15 Minuten)
        let mut pid = None;
        while chrono::Utc::now().timestamp() - opened < 900 {
            pid = find_pid(&mut sys, &game_dir, "java");
            if pid.is_some() || !mc.watching.lock().unwrap().contains(&id) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        let cancelled = !mc.watching.lock().unwrap().remove(&id);
        let restore_now = |app: &AppHandle| {
            let root = super::root(&app.state::<AppState>().settings());
            let _ = super::official::restore(&root, Some(&id));
        };
        let Some(pid) = pid else {
            restore_now(&app);
            if cancelled {
                emit_progress(&app, &id, "ready", 1, 1, "");
            } else {
                emit_progress(&app, &id, "error", 0, 0, "Kein Spielstart erkannt. Im Minecraft Launcher das Profil „(Multi Link)“ wählen und Spielen drücken.");
            }
            return;
        };
        let started = chrono::Utc::now().timestamp();
        mc.logs.lock().unwrap().insert(id.clone(), Default::default());
        mc.running.lock().unwrap().insert(id.clone(), super::Running { pid: pid.as_u32(), started });
        emit_progress(&app, &id, "done", 1, 1, "");
        let _ = app.emit("mc-started", serde_json::json!({ "id": id }));
        {
            let (app, id) = (app.clone(), id.clone());
            let _ = app.clone().run_on_main_thread(move || after_start(&app, &id));
        }

        // 2) Log-Datei mitlesen, solange das Spiel läuft
        let log = game_dir.join("logs").join("latest.log");
        let mut offset: u64 = 0;
        let mut fresh = false; // erst lesen, wenn die Datei zu diesem Start gehört
        let mut buf = String::new();
        let read_new = |offset: &mut u64, buf: &mut String| {
            use std::io::{Seek, SeekFrom};
            let Ok(mut f) = std::fs::File::open(&log) else { return };
            let len = f.metadata().map(|m| m.len()).unwrap_or(0);
            if len < *offset {
                *offset = 0; // neue Datei
            }
            if f.seek(SeekFrom::Start(*offset)).is_err() {
                return;
            }
            let mut chunk = vec![];
            if f.read_to_end(&mut chunk).is_ok() {
                *offset += chunk.len() as u64;
                buf.push_str(&String::from_utf8_lossy(&chunk));
                while let Some(i) = buf.find('\n') {
                    let line = buf[..i].trim_end_matches('\r').to_string();
                    buf.drain(..=i);
                    mc.push_log(&id, line.clone());
                    let _ = app.emit("mc-log", serde_json::json!({ "id": id, "line": line }));
                }
            }
        };
        loop {
            if !fresh {
                fresh = std::fs::metadata(&log)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .is_some_and(|d| d.as_secs() as i64 >= opened - 5);
            }
            if fresh {
                read_new(&mut offset, &mut buf);
            }
            sys.refresh_processes(ProcessesToUpdate::Some(&[Pid::from_u32(pid.as_u32())]), true);
            if sys.process(pid).is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        if fresh {
            read_new(&mut offset, &mut buf);
        }

        // 3) Absturz? Neuer Absturzbericht oder Hinweis im Log
        let report = std::fs::read_dir(game_dir.join("crash-reports"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                e.metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .is_some_and(|d| d.as_secs() as i64 >= started - 5)
            })
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .next();
        let logged_crash = mc.logs.lock().unwrap().get(&id).is_some_and(|b| {
            b.iter().any(|l| l.contains("Game crashed!") || l.contains("---- Minecraft Crash Report") || l.contains("Exception in thread \"main\""))
        });
        let code = if report.is_some() || logged_crash { 1 } else { 0 };
        let extra = report.map(|r| r.lines().take(400).map(str::to_string).collect());
        // Offiziellen Launcher wieder auf den Stand vor Multi Link setzen
        restore_now(&app);
        finish(&app, &id, started, code, extra);
    });
}

/// Log-Fenster öffnen bzw. auf die Instanz umschalten.
pub fn open_log_window(app: &AppHandle, id: &str) {
    if let Some(w) = app.get_webview_window("mclog") {
        let _ = app.emit_to("mclog", "mclog-show", serde_json::json!({ "id": id }));
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let url = tauri::WebviewUrl::App(format!("logwin.html?id={id}").into());
    let _ = tauri::WebviewWindowBuilder::new(app, "mclog", url)
        .title("Minecraft – Log")
        .inner_size(820.0, 560.0)
        .min_inner_size(520.0, 320.0)
        .background_color(tauri::window::Color(11, 13, 23, 255))
        .additional_browser_args(&crate::overlay::browser_args(app))
        .build();
}

/// Laufende Instanz hart beenden (samt Unterprozessen).
pub fn kill(app: &AppHandle, id: &str) -> Result<(), String> {
    let pid = app.state::<AppState>().mc.running.lock().unwrap().get(id).map(|r| r.pid).ok_or("Instanz läuft nicht")?;
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.status().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Erkennung eines fremd gestarteten Prozesses am Spielordner (echter Prozess)
    #[test]
    fn prozess_erkennen() {
        let dir = std::env::temp_dir().join("ml-erkennung").join("minecraft");
        // PowerShell wartet 6 s; alles nach "#" ist Kommentar, steht aber in der Befehlszeile
        let mut child = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", "Start-Sleep -Seconds 6; #", "--gameDir"])
            .arg(&dir)
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(800));
        let mut sys = sysinfo::System::new();
        let found = find_pid(&mut sys, &dir, "powershell");
        let other = find_pid(&mut sys, &dir.with_file_name("anders"), "powershell");
        let _ = child.kill();
        assert_eq!(found.map(|p| p.as_u32()), Some(child.id()));
        assert!(other.is_none());
    }

    /// Manuell: `cargo test --release echter_start -- --ignored --nocapture`
    /// Lädt Minecraft + Loader in einen Testordner und startet das Spiel kurz mit einem
    /// Platzhalter-Profil, um den Startbefehl zu prüfen. Gehört nicht zur App.
    #[test]
    #[ignore]
    fn echter_start() {
        let mc = std::env::var("ML_MC").unwrap_or("1.21.4".into());
        let loader = std::env::var("ML_LOADER").unwrap_or("fabric".into());
        let root = std::env::temp_dir().join("ml-mc-real");
        let http = reqwest::Client::builder().user_agent("MultiLink-Test").build().unwrap();
        let mut inst = instances::Instance {
            id: format!("t-{loader}"), name: "Test".into(), mc_version: mc, loader, ram_mb: 2048, ..Default::default()
        };
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let report = |s: &str, d: usize, t: usize, m: &str| { if d == t || d == 0 { println!("{s} {d}/{t} {m}") } };
        let (merged, javaw) = rt.block_on(prepare_core(&http, &root, &mut inst, &report)).expect("Vorbereitung");
        let profile = auth::Profile { uuid: "00000000000000000000000000000000".into(), name: "Tester".into(),
            access_token: "0".into(), xuid: String::new(), expires: 0 };
        let args = build_args(&root, &inst, &merged, &profile).expect("Argumente");
        let mut child = std::process::Command::new(javaw.with_file_name("java.exe")).args(&args)
            .current_dir(instances::game_dir(&root, &inst.id))
            .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
        let out = child.stdout.take().unwrap();
        let mut seen = vec![];
        let start = std::time::Instant::now();
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            println!("{line}");
            seen.push(line.clone());
            if line.contains("Backend library: LWJGL") || line.contains("Sound engine started") || start.elapsed().as_secs() > 120 {
                break;
            }
        }
        let _ = child.kill();
        assert!(seen.iter().any(|l| l.contains("LWJGL") || l.contains("Sound engine")), "Spiel kam nicht bis zur Grafik");
    }

    #[test]
    fn argumente() {
        let list = json!(["--username", "${auth_player_name}",
            {"rules":[{"action":"allow","features":{"is_demo_user":true}}],"value":"--demo"},
            {"rules":[{"action":"allow","os":{"name":"windows"}}],"value":["-Dos=win"]}]);
        let a = collect(&list);
        assert_eq!(a, vec!["--username", "${auth_player_name}", "-Dos=win"]);
        let vars = HashMap::from([("auth_player_name", "Steve".to_string())]);
        assert_eq!(subst("${auth_player_name}", &vars), "Steve");
    }
}
