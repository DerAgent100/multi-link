//! Server-Prozess: Starten/Stoppen, Konsole (Befehle über stdin), Live-Log, Spielerliste,
//! automatisches Stoppen bei leerem Server, automatische Backups, UPnP und Auto-Start-Wächter.

use super::super::{java, root};
use super::{backup, dir, load, net, save, SrvRun};
use crate::state::AppState;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

pub fn log_key(id: &str) -> String {
    format!("srv:{id}")
}

fn emit_status(app: &AppHandle, id: &str, status: &str, extra: serde_json::Value) {
    let _ = app.emit("srv-status", serde_json::json!({ "id": id, "status": status, "extra": extra }));
}

/// Spielername aus einer Logzeile „… : Name joined the game“ / „left the game“.
pub fn player_event(line: &str) -> Option<(String, bool)> {
    for (needle, joined) in [(" joined the game", true), (" left the game", false)] {
        if let Some(i) = line.find(needle) {
            let head = &line[..i];
            let name = head.rsplit(": ").next()?.trim();
            if !name.is_empty() && !name.contains(' ') && name.len() <= 16 {
                return Some((name.to_string(), joined));
            }
        }
    }
    None
}

pub fn eula_ok(root: &std::path::Path, id: &str) -> bool {
    std::fs::read_to_string(dir(root, id).join("eula.txt")).is_ok_and(|t| t.lines().any(|l| l.trim() == "eula=true"))
}

/// Server starten (läuft im Hintergrund weiter).
pub fn start(app: &AppHandle, id: &str) -> Result<(), String> {
    let st = app.state::<AppState>();
    let r = root(&st.settings());
    let mut def = load(&r, id).ok_or("Server nicht gefunden")?;
    if !def.installed {
        return Err("Server ist noch nicht eingerichtet".into());
    }
    if st.mc.servers.running.lock().unwrap().contains_key(id) {
        return Err("Server läuft bereits".into());
    }
    if !eula_ok(&r, id) {
        return Err("Bitte zuerst der Minecraft-EULA zustimmen (Server › Einstellungen).".into());
    }
    disarm(app, id);
    std::thread::sleep(std::time::Duration::from_millis(300)); // Port des Wächters freigeben

    let javaw = java::exe(&r, &def.java_component, false);
    let java = javaw.with_file_name("java.exe");
    let ram = def.ram_mb.max(1024);
    let mut cmd = std::process::Command::new(if java.exists() { java } else { javaw });
    cmd.arg(format!("-Xmx{ram}M"))
        .arg(format!("-Xms{}M", (ram / 2).clamp(512, 4096)))
        .args(&def.launch)
        .current_dir(dir(&r, id))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Server konnte nicht starten: {e}"))?;
    let started = chrono::Utc::now().timestamp();
    let run = Arc::new(SrvRun {
        pid: child.id(),
        stdin: Mutex::new(child.stdin.take().ok_or("Keine Konsole")?),
        started,
        ready: AtomicBool::new(false),
        players: Mutex::new(Default::default()),
        stop: AtomicBool::new(false),
    });
    st.mc.servers.running.lock().unwrap().insert(id.into(), run.clone());
    st.mc.logs.lock().unwrap().insert(log_key(id), Default::default());
    def.last_started = started;
    let _ = save(&r, &def);
    emit_status(app, id, "starting", serde_json::Value::Null);

    // Portfreigabe im Router
    if def.upnp {
        let (app2, id2, port) = (app.clone(), id.to_string(), def.port);
        std::thread::spawn(move || {
            let res = net::upnp_open(port);
            let _ = app2.emit("srv-net", serde_json::json!({ "id": id2, "ok": res.is_ok(), "ip": res.as_ref().ok().map(|i| i.to_string()), "error": res.err() }));
        });
    }

    // Ausgabe: Der Server puffert seine Konsolenausgabe, wenn sie umgeleitet wird. Deshalb kommt
    // das eigentliche Log aus logs/latest.log; stdout/stderr liefern nur Zeilen außerhalb des
    // Loggers (z. B. Java-Fehler vor dem Start) – und müssen gelesen werden, damit nichts blockiert.
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>)]
        .into_iter()
        .flatten()
    {
        let (app, id, run) = (app.clone(), id.to_string(), run.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                if !is_logger_line(&line) {
                    handle_line(&app, &id, &run, line);
                }
            }
        });
    }
    {
        let (app, id, run) = (app.clone(), id.to_string(), run.clone());
        let log = dir(&r, id.as_str()).join("logs").join("latest.log");
        std::thread::spawn(move || tail_log(&app, &id, &run, &log, started));
    }

    // Wächter: leerer Server, automatische Backups
    {
        let (app, id, run) = (app.clone(), id.to_string(), run.clone());
        std::thread::spawn(move || {
            let mut empty_since: Option<i64> = None;
            let mut last_backup = chrono::Utc::now().timestamp();
            loop {
                for _ in 0..30 {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    if run.stop.load(Ordering::SeqCst) {
                        return;
                    }
                }
                let st = app.state::<AppState>();
                if !st.mc.servers.running.lock().unwrap().contains_key(&id) {
                    return;
                }
                let r = root(&st.settings());
                let Some(def) = load(&r, &id) else { return };
                if !run.ready.load(Ordering::SeqCst) {
                    continue;
                }
                let now = chrono::Utc::now().timestamp();
                let empty = run.players.lock().unwrap().is_empty();
                empty_since = if empty { empty_since.or(Some(now)) } else { None };
                if def.auto_stop_minutes > 0 && empty_since.is_some_and(|t| now - t >= def.auto_stop_minutes as i64 * 60) {
                    let _ = send(&app, &id, "stop");
                    return;
                }
                if def.backup_minutes > 0 && now - last_backup >= def.backup_minutes as i64 * 60 {
                    last_backup = now;
                    let _ = send(&app, &id, "save-off");
                    let _ = send(&app, &id, "save-all flush");
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let res = backup::create(&r, &id, &super::level_name(&r, &id), "auto", def.backup_keep);
                    let _ = send(&app, &id, "save-on");
                    let _ = app.emit("srv-backup", serde_json::json!({ "id": id, "ok": res.is_ok(), "error": res.err() }));
                }
            }
        });
    }

    // Ende abwarten
    {
        let (app, id, run) = (app.clone(), id.to_string(), run.clone());
        std::thread::spawn(move || {
            let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
            std::thread::sleep(std::time::Duration::from_millis(800)); // letzte Logzeilen
            run.stop.store(true, Ordering::SeqCst);
            let st = app.state::<AppState>();
            st.mc.servers.running.lock().unwrap().remove(&id);
            let r = root(&st.settings());
            if let Some(def) = load(&r, &id) {
                if def.upnp {
                    net::upnp_close(def.port);
                }
            }
            emit_status(&app, &id, "stopped", serde_json::json!({ "code": code }));
            arm(&app, &id);
        });
    }
    Ok(())
}

/// Zeile aus dem Logger („[12:00:00] [Thread/INFO]: …“)? Die kommen über logs/latest.log.
pub fn is_logger_line(line: &str) -> bool {
    line.starts_with('[') && line.contains("]: ")
}

/// Eine Logzeile verarbeiten: Status, Spieler, Log-Puffer, Ereignis.
fn handle_line(app: &AppHandle, id: &str, run: &SrvRun, line: String) {
    if !run.ready.load(Ordering::SeqCst) && line.contains("Done (") && line.contains(")! For help") {
        run.ready.store(true, Ordering::SeqCst);
        emit_status(app, id, "online", serde_json::Value::Null);
    }
    if let Some((name, joined)) = player_event(&line) {
        let mut p = run.players.lock().unwrap();
        if joined { p.insert(name); } else { p.remove(&name); }
        let list: Vec<String> = p.iter().cloned().collect();
        drop(p);
        let _ = app.emit("srv-players", serde_json::json!({ "id": id, "players": list }));
    }
    app.state::<AppState>().mc.push_log(&log_key(id), line.clone());
    let _ = app.emit("srv-log", serde_json::json!({ "id": id, "line": line }));
}

/// logs/latest.log mitlesen, solange der Server läuft (erst ab der Datei dieses Starts).
fn tail_log(app: &AppHandle, id: &str, run: &SrvRun, log: &std::path::Path, started: i64) {
    use std::io::{Seek, SeekFrom};
    let mut offset: u64 = 0;
    let mut buf = String::new();
    let mut fresh = false;
    let read_new = |offset: &mut u64, buf: &mut String| {
        let Ok(mut f) = std::fs::File::open(log) else { return };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < *offset {
            *offset = 0;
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
                handle_line(app, id, run, line);
            }
        }
    };
    loop {
        let stopping = run.stop.load(Ordering::SeqCst);
        if !fresh {
            fresh = std::fs::metadata(log)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .is_some_and(|d| d.as_secs() as i64 >= started - 2);
        }
        if fresh {
            read_new(&mut offset, &mut buf);
        }
        if stopping {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
}

/// Befehl an die Serverkonsole senden.
pub fn send(app: &AppHandle, id: &str, cmd: &str) -> Result<(), String> {
    let cmd = cmd.trim().trim_start_matches('/');
    if cmd.is_empty() || cmd.contains(['\n', '\r']) {
        return Err("Ungültiger Befehl".into());
    }
    let run = app.state::<AppState>().mc.servers.running.lock().unwrap().get(id).cloned().ok_or("Server läuft nicht")?;
    let mut stdin = run.stdin.lock().unwrap();
    writeln!(stdin, "{cmd}").and_then(|_| stdin.flush()).map_err(|e| e.to_string())
}

/// Sauber stoppen; nach 60 s hart beenden.
pub fn stop(app: &AppHandle, id: &str) -> Result<(), String> {
    send(app, id, "stop")?;
    let (app, id) = (app.clone(), id.to_string());
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(60));
        let _ = kill(&app, &id);
    });
    Ok(())
}

pub fn kill(app: &AppHandle, id: &str) -> Result<(), String> {
    let pid = app.state::<AppState>().mc.servers.running.lock().unwrap().get(id).map(|r| r.pid).ok_or("Server läuft nicht")?;
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.status().map(|_| ()).map_err(|e| e.to_string())
}

/// Auto-Start-Wächter einschalten (falls eingestellt und Server aus).
pub fn arm(app: &AppHandle, id: &str) {
    let st = app.state::<AppState>();
    let r = root(&st.settings());
    let Some(def) = load(&r, id) else { return };
    if !def.auto_start || !def.installed || st.mc.servers.running.lock().unwrap().contains_key(id) {
        return;
    }
    disarm(app, id);
    let keep = Arc::new(AtomicBool::new(true));
    let (app2, id2) = (app.clone(), id.to_string());
    let motd = super::read_properties(&dir(&r, id).join("server.properties")).get("motd").cloned().unwrap_or(def.name.clone());
    match net::listen(def.port, motd, keep.clone(), move || {
        // fehlende Mods nachladen, dann starten
        if let Ok(t) = super::target(&root(&app2.state::<AppState>().settings()), &id2) {
            let http = app2.state::<AppState>().mc.http.clone();
            let key = crate::secrets::get("curseforge_api_key");
            let _ = tauri::async_runtime::block_on(super::super::deps::ensure(&http, key.as_deref(), &t, &[]));
        }
        let _ = start(&app2, &id2).map_err(|e| emit_status(&app2, &id2, "error", serde_json::json!({ "error": e })));
    }) {
        Ok(()) => {
            st.mc.servers.listeners.lock().unwrap().insert(id.into(), keep);
            emit_status(app, id, "sleeping", serde_json::Value::Null);
        }
        Err(e) => emit_status(app, id, "error", serde_json::json!({ "error": e })),
    }
}

pub fn disarm(app: &AppHandle, id: &str) {
    if let Some(k) = app.state::<AppState>().mc.servers.listeners.lock().unwrap().remove(id) {
        k.store(false, Ordering::SeqCst);
    }
}

pub fn sleeping(app: &AppHandle, id: &str) -> bool {
    app.state::<AppState>().mc.servers.listeners.lock().unwrap().get(id).is_some_and(|k| k.load(Ordering::SeqCst))
}

/// CPU (%) und Arbeitsspeicher (MB) des Serverprozesses.
pub fn stats(pid: u32) -> (f32, u64) {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let mut sys = System::new();
    let p = Pid::from_u32(pid);
    let kind = ProcessRefreshKind::nothing().with_cpu().with_memory();
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[p]), true, kind);
    std::thread::sleep(std::time::Duration::from_millis(400));
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[p]), true, kind);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    sys.process(p).map(|x| (x.cpu_usage() / cores, x.memory() / 1024 / 1024)).unwrap_or((0.0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loggerzeilen() {
        assert!(is_logger_line("[17:02:42] [Server thread/INFO]: Done (4.518s)! For help, type \"help\""));
        assert!(!is_logger_line("Herunterladen der Bibliothek net.fabricmc:fabric-loader:0.20.1"));
        assert!(!is_logger_line("Exception in thread \"main\" java.lang.Error"));
    }

    #[test]
    fn spieler_erkennen() {
        assert_eq!(player_event("[18:44:12] [Server thread/INFO]: Steve_42 joined the game"), Some(("Steve_42".into(), true)));
        assert_eq!(player_event("[18:50:12] [Server thread/INFO] [minecraft/MinecraftServer]: Alex left the game"), Some(("Alex".into(), false)));
        assert_eq!(player_event("[18:47:02] [Server thread/INFO]: <Alex> I joined the game yesterday"), None);
    }
}
