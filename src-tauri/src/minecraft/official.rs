//! Start über den offiziellen Minecraft Launcher: Multi Link trägt die Instanz als Profil
//! ein (eigener Spielordner, Loader-Version, Java, RAM) und öffnet den Launcher. Die
//! Anmeldung übernimmt der Launcher. Danach erkennt Multi Link das laufende Spiel am
//! Spielordner und liest dessen Log-Datei mit.

use super::{instances, java, versions};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Package-Family des Minecraft Launchers aus dem Microsoft Store / der Xbox-App
const STORE_APP: &str = r"shell:AppsFolder\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft";

pub fn dot_minecraft() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join(".minecraft")
}

pub fn profile_key(id: &str) -> String {
    format!("multilink-{id}")
}

/// Ist ein offizieller Launcher vorhanden? (klassische Installation oder Store-App)
pub fn available() -> bool {
    exe_candidates().iter().any(|p| p.exists()) || store_installed()
}

fn exe_candidates() -> Vec<PathBuf> {
    let mut v = vec![];
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(p) = std::env::var(var) {
            v.push(PathBuf::from(p).join("Minecraft Launcher").join("MinecraftLauncher.exe"));
        }
    }
    v
}

fn store_installed() -> bool {
    // Store-Apps legen ihre Daten unter %LOCALAPPDATA%\Packages\<Family> ab
    dirs::data_local_dir()
        .map(|d| d.join("Packages").join("Microsoft.4297127D64EC6_8wekyb3d8bbwe").exists())
        .unwrap_or(false)
}

/// Profil der Instanz in `launcher_profiles.json` eintragen bzw. aktualisieren.
/// Andere Profile und Einstellungen bleiben unverändert.
pub fn write_profile(dot: &Path, inst: &instances::Instance, game_dir: &Path, javaw: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dot).map_err(|e| e.to_string())?;
    let file = dot.join("launcher_profiles.json");
    let mut doc: Value = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({ "profiles": {}, "settings": {}, "version": 3 }));
    if !doc["profiles"].is_object() {
        doc["profiles"] = json!({});
    }
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let key = profile_key(&inst.id);
    let created = doc["profiles"][&key]["created"].as_str().map(str::to_string).unwrap_or_else(|| now.clone());
    let ram = inst.ram_mb.max(512);
    let mut java_args = format!("-Xmx{ram}M -Xms{}M", (ram / 2).clamp(256, 2048));
    if !inst.java_args.trim().is_empty() {
        java_args.push(' ');
        java_args.push_str(inst.java_args.trim());
    }
    doc["profiles"][&key] = json!({
        "name": format!("{} (Multi Link)", inst.name),
        "type": "custom",
        "created": created,
        "lastUsed": now,
        "icon": "Grass",
        "lastVersionId": inst.version_id,
        "gameDir": game_dir.to_string_lossy(),
        "javaDir": javaw.to_string_lossy(),
        "javaArgs": java_args,
    });
    let tmp = file.with_extension("json.multilink");
    std::fs::write(&tmp, serde_json::to_string_pretty(&doc).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &file).map_err(|e| e.to_string())
}

/// Versionsdateien des Loaders und lokal erzeugte Bibliotheken (Forge/NeoForge) in den
/// Ordner des offiziellen Launchers kopieren. Alles mit Download-Adresse lädt der Launcher selbst.
/// Liefert die Dateien, die neu angelegt wurden (für das spätere Aufräumen).
pub fn sync_files(root: &Path, dot: &Path, version_id: &str) -> Result<Vec<PathBuf>, String> {
    let mut created = vec![];
    let mut cur = Some(version_id.to_string());
    let mut depth = 0;
    while let Some(id) = cur {
        depth += 1;
        if depth > 8 {
            break;
        }
        let src = versions::json_path(root, &id);
        let v = versions::read_json(root, &id).ok_or_else(|| format!("Versionsdatei {id} fehlt"))?;
        cur = v["inheritsFrom"].as_str().map(str::to_string);
        // Vanilla-Versionen kennt der Launcher selbst
        if cur.is_none() {
            break;
        }
        let dst = versions::json_path(dot, &id);
        if !dst.exists() {
            std::fs::create_dir_all(dst.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
            created.push(dst);
        }
    }
    let merged = versions::merged(root, version_id)?;
    let libroot = root.join("libraries");
    for l in versions::libraries(root, &merged) {
        if !l.dl.url.is_empty() {
            continue;
        }
        let Ok(rel) = l.dl.path.strip_prefix(&libroot) else { continue };
        let dst = dot.join("libraries").join(rel);
        if dst.exists() || !l.dl.path.exists() {
            continue;
        }
        if let Some(p) = dst.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&l.dl.path, &dst).map_err(|e| e.to_string())?;
        created.push(dst);
    }
    Ok(created)
}

/// Offiziellen Launcher öffnen.
pub fn open() -> Result<(), String> {
    let mut cmd = match exe_candidates().into_iter().find(|p| p.exists()) {
        Some(exe) => std::process::Command::new(exe),
        None if store_installed() => {
            let mut c = std::process::Command::new("explorer.exe");
            c.arg(STORE_APP);
            c
        }
        None => return Err("Der offizielle Minecraft Launcher ist nicht installiert.".into()),
    };
    cmd.spawn().map(|_| ()).map_err(|e| format!("Minecraft Launcher ließ sich nicht öffnen: {e}"))
}

/// Alles vorbereiten (vorher sichern) und den Launcher öffnen.
pub fn launch(root: &Path, inst: &instances::Instance, merged: &Value) -> Result<(), String> {
    let dot = dot_minecraft();
    let javaw = java::exe(root, &java::component(merged), false);
    backup_profiles(root, &dot)?;
    let created = sync_files(root, &dot, &inst.version_id)?;
    record(root, &inst.id, &created)?;
    write_profile(&dot, inst, &instances::game_dir(root, &inst.id), &javaw)?;
    open()
}

// ---------- Sichern und Wiederherstellen ----------
//
// Vor jeder Änderung wird `launcher_profiles.json` gesichert (die letzten 10 Stände bleiben in
// `<minecraft>/official-backup/`). Welche Dateien Multi Link im Launcher-Ordner angelegt hat,
// steht in `official-backup/changes.json`. Nach der Sitzung (und beim nächsten Programmstart,
// falls Multi Link zwischendurch beendet wurde) wird genau das wieder entfernt.

fn backup_dir(root: &Path) -> PathBuf {
    root.join("official-backup")
}

fn backup_profiles(root: &Path, dot: &Path) -> Result<(), String> {
    let src = dot.join("launcher_profiles.json");
    if !src.exists() {
        return Ok(());
    }
    let dir = backup_dir(root);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    std::fs::copy(&src, dir.join(format!("launcher_profiles_{stamp}.json"))).map_err(|e| e.to_string())?;
    // nur die letzten 10 Sicherungen behalten
    let mut old: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("launcher_profiles_")))
        .collect();
    old.sort();
    while old.len() > 10 {
        let _ = std::fs::remove_file(old.remove(0));
    }
    Ok(())
}

fn changes_file(root: &Path) -> PathBuf {
    backup_dir(root).join("changes.json")
}

fn read_changes(root: &Path) -> serde_json::Map<String, Value> {
    std::fs::read_to_string(changes_file(root))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn write_changes(root: &Path, map: &serde_json::Map<String, Value>) -> Result<(), String> {
    std::fs::create_dir_all(backup_dir(root)).map_err(|e| e.to_string())?;
    if map.is_empty() {
        let _ = std::fs::remove_file(changes_file(root));
        return Ok(());
    }
    std::fs::write(changes_file(root), serde_json::to_string_pretty(map).unwrap()).map_err(|e| e.to_string())
}

/// Merken, was für diese Instanz im Launcher-Ordner angelegt wurde.
fn record(root: &Path, id: &str, created: &[PathBuf]) -> Result<(), String> {
    let mut map = read_changes(root);
    let mut files: Vec<String> = map
        .get(id)
        .and_then(|v| v["files"].as_array())
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    for f in created {
        let f = f.to_string_lossy().to_string();
        if !files.contains(&f) {
            files.push(f);
        }
    }
    map.insert(id.into(), json!({ "profile": profile_key(id), "files": files }));
    write_changes(root, &map)
}

/// Beim Programmstart: alles von Multi Link aus dem offiziellen Launcher entfernen
/// (offene Änderungen und Profile `multilink-*`, die der Launcher evtl. erneut gespeichert hat).
pub fn cleanup_on_start(root: &Path) {
    let _ = restore(root, None);
    let pfile = dot_minecraft().join("launcher_profiles.json");
    let Some(mut doc) = std::fs::read_to_string(&pfile).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
    let Some(p) = doc["profiles"].as_object_mut() else { return };
    let before = p.len();
    p.retain(|k, _| !k.starts_with("multilink-"));
    if p.len() != before {
        let tmp = pfile.with_extension("json.multilink");
        if std::fs::write(&tmp, serde_json::to_string_pretty(&doc).unwrap()).is_ok() {
            let _ = std::fs::rename(&tmp, &pfile);
        }
    }
}

/// Änderungen am offiziellen Launcher zurücknehmen: Profil entfernen, angelegte Dateien löschen.
/// `only`: nur diese Instanz, sonst alle offenen Änderungen.
pub fn restore(root: &Path, only: Option<&str>) -> Result<usize, String> {
    restore_in(root, &dot_minecraft(), only)
}

fn restore_in(root: &Path, dot: &Path, only: Option<&str>) -> Result<usize, String> {
    let dot = dot.to_path_buf();
    let mut map = read_changes(root);
    let ids: Vec<String> = map.keys().filter(|k| only.is_none_or(|o| o == k.as_str())).cloned().collect();
    if ids.is_empty() {
        return Ok(0);
    }
    // Profile entfernen (der Rest der Datei bleibt, wie der Launcher ihn zuletzt geschrieben hat)
    let pfile = dot.join("launcher_profiles.json");
    if let Some(mut doc) = std::fs::read_to_string(&pfile).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        let mut changed = false;
        if let Some(p) = doc["profiles"].as_object_mut() {
            for id in &ids {
                changed |= p.remove(&profile_key(id)).is_some();
            }
        }
        if changed {
            let tmp = pfile.with_extension("json.multilink");
            std::fs::write(&tmp, serde_json::to_string_pretty(&doc).unwrap()).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &pfile).map_err(|e| e.to_string())?;
        }
    }
    // Angelegte Dateien und dadurch leer gewordene Ordner entfernen (nur innerhalb von .minecraft)
    for id in &ids {
        let files: Vec<PathBuf> = map[id]["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(PathBuf::from)
            .filter(|p| p.starts_with(&dot))
            .collect();
        for f in files {
            let _ = std::fs::remove_file(&f);
            let mut dir = f.parent().map(Path::to_path_buf);
            while let Some(d) = dir {
                if d == dot || !d.starts_with(&dot) || std::fs::remove_dir(&d).is_err() {
                    break;
                }
                dir = d.parent().map(Path::to_path_buf);
            }
        }
        map.remove(id);
    }
    write_changes(root, &map)?;
    Ok(ids.len())
}

/// Steht der Spielordner der Instanz in der Befehlszeile (`--gameDir <ordner>`)?
pub fn cmd_matches(cmd: &[String], game_dir: &Path) -> bool {
    let want = game_dir.to_string_lossy().to_lowercase().replace('/', "\\");
    let want = want.trim_end_matches('\\');
    cmd.windows(2).any(|w| {
        w[0] == "--gameDir" && w[1].to_lowercase().replace('/', "\\").trim_end_matches('\\') == want
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profil_schreiben() {
        let dot = std::env::temp_dir().join(format!("ml-dot-{}", std::process::id()));
        std::fs::create_dir_all(&dot).unwrap();
        std::fs::write(
            dot.join("launcher_profiles.json"),
            r#"{"profiles":{"abc":{"name":"Eigenes","type":"custom"}},"settings":{"keepLauncherOpen":true},"version":3}"#,
        )
        .unwrap();
        let inst = instances::Instance {
            id: "better-mc".into(), name: "Better MC".into(), version_id: "fabric-loader-0.16.9-1.21.4".into(),
            ram_mb: 6144, java_args: "-XX:+UseG1GC".into(), ..Default::default()
        };
        write_profile(&dot, &inst, Path::new(r"C:\x\instances\better-mc\minecraft"), Path::new(r"C:\x\javaw.exe")).unwrap();
        let d: Value = serde_json::from_str(&std::fs::read_to_string(dot.join("launcher_profiles.json")).unwrap()).unwrap();
        assert_eq!(d["profiles"]["abc"]["name"], "Eigenes");
        assert_eq!(d["settings"]["keepLauncherOpen"], true);
        let p = &d["profiles"]["multilink-better-mc"];
        assert_eq!(p["lastVersionId"], "fabric-loader-0.16.9-1.21.4");
        assert_eq!(p["javaArgs"], "-Xmx6144M -Xms2048M -XX:+UseG1GC");
        assert_eq!(p["gameDir"], r"C:\x\instances\better-mc\minecraft");
        let _ = std::fs::remove_dir_all(dot);
    }

    #[test]
    fn sichern_und_wiederherstellen() {
        // eigener Testordner statt des echten .minecraft: dot wird hier über die Funktionen direkt geprüft
        let root = std::env::temp_dir().join(format!("ml-restore-{}", std::process::id()));
        let dot = root.join("dot-minecraft");
        std::fs::create_dir_all(&dot).unwrap();
        std::fs::write(dot.join("launcher_profiles.json"), r#"{"profiles":{"multilink-t":{"name":"T"},"eigen":{"name":"E"}}}"#).unwrap();
        let marker = dot.join("versions").join("fabric-x").join("fabric-x.json");
        std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
        std::fs::write(&marker, "{}").unwrap();
        record(&root, "t", &[marker.clone()]).unwrap();
        assert!(changes_file(&root).exists());
        assert_eq!(restore_in(&root, &dot, Some("t")).unwrap(), 1);
        assert!(!marker.exists());
        let d: Value = serde_json::from_str(&std::fs::read_to_string(dot.join("launcher_profiles.json")).unwrap()).unwrap();
        assert!(d["profiles"].get("multilink-t").is_none());
        assert_eq!(d["profiles"]["eigen"]["name"], "E");
        assert!(!marker.parent().unwrap().exists(), "leerer Ordner bleibt nicht zurück");
        assert!(!changes_file(&root).exists());
        assert_eq!(restore_in(&root, &dot, None).unwrap(), 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn befehlszeile() {
        let cmd: Vec<String> = ["javaw", "--username", "x", "--gameDir", r"C:\Users\A\instances\t\minecraft", "--assetsDir", "y"]
            .iter().map(|s| s.to_string()).collect();
        assert!(cmd_matches(&cmd, Path::new(r"c:\users\a\instances\t\minecraft\")));
        assert!(!cmd_matches(&cmd, Path::new(r"C:\Users\A\instances\other\minecraft")));
    }
}
