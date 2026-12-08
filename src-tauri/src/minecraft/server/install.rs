//! Server-Installation: Java, Fabric-Server-Starter bzw. Forge/NeoForge-Installer (--installServer).

use super::super::download::{self, Dl};
use super::super::{java, loaders, versions};
use super::{dir, save, ServerDef};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Rückmeldung: (Stufe, fertig, gesamt, Text)
pub type Report<'a> = &'a (dyn Fn(&str, usize, usize, &str) + Send + Sync);

fn find_file(base: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    for e in std::fs::read_dir(base).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name, depth - 1) {
                return Some(f);
            }
        } else if e.file_name() == name {
            return Some(p);
        }
    }
    None
}

/// Startbefehl eines Forge/NeoForge-Servers ermitteln (modern: @win_args.txt, alt: forge-*.jar).
pub fn forge_launch(server_dir: &Path) -> Option<Vec<String>> {
    if let Some(args) = find_file(&server_dir.join("libraries"), "win_args.txt", 8) {
        let rel = args.strip_prefix(server_dir).ok()?.to_string_lossy().replace('\\', "/");
        let mut v = vec![];
        if server_dir.join("user_jvm_args.txt").exists() {
            v.push("@user_jvm_args.txt".to_string());
        }
        v.push(format!("@{rel}"));
        v.push("nogui".into());
        return Some(v);
    }
    let jar = std::fs::read_dir(server_dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).find(|n| {
        (n.starts_with("forge-") || n.starts_with("neoforge-")) && n.ends_with(".jar") && !n.contains("installer")
    })?;
    Some(vec!["-jar".into(), jar, "nogui".into()])
}

/// Server einrichten. `accept_eula`: der Nutzer hat der Minecraft-EULA ausdrücklich zugestimmt.
pub async fn install(http: &reqwest::Client, root: &Path, def: &mut ServerDef, accept_eula: bool, report: Report<'_>) -> Result<(), String> {
    let sd = dir(root, &def.id);
    std::fs::create_dir_all(&sd).map_err(|e| e.to_string())?;

    report("version", 0, 1, &def.mc_version);
    let vanilla = versions::ensure_vanilla(http, root, &def.mc_version).await?;
    def.java_component = java::component(&vanilla);
    report("java", 0, 1, "");
    let javaw = java::ensure(http, root, &def.java_component, |d, t| report("java", d, t, "")).await?;

    if def.loader_version.is_empty() {
        def.loader_version = loaders::list(http, &def.loader, &def.mc_version)
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| format!("Kein {} für Minecraft {}", def.loader, def.mc_version))?;
    }
    report("loader", 0, 1, &format!("{} {}", def.loader, def.loader_version));
    match def.loader.as_str() {
        "fabric" => {
            let inst: Value = download::get_json(http, "https://meta.fabricmc.net/v2/versions/installer").await?;
            let iv = inst[0]["version"].as_str().ok_or("Fabric-Installer nicht gefunden")?;
            let url = format!(
                "https://meta.fabricmc.net/v2/versions/loader/{}/{}/{iv}/server/jar",
                def.mc_version, def.loader_version
            );
            let jar = sd.join("fabric-server-launch.jar");
            let _ = std::fs::remove_file(&jar);
            download::fetch_all(http, vec![Dl { url, path: jar, sha1: None, size: None }], |_, _| {}).await?;
            // Vanilla-Server-JAR gleich mitladen (sonst lädt der Starter es beim ersten Start)
            if let (Some(u), Some(h)) = (vanilla["downloads"]["server"]["url"].as_str(), vanilla["downloads"]["server"]["sha1"].as_str()) {
                download::fetch_all(http, vec![Dl { url: u.into(), path: sd.join("server.jar"), sha1: Some(h.into()), size: None }], |_, _| {}).await?;
            }
            def.launch = vec!["-jar".into(), "fabric-server-launch.jar".into(), "nogui".into()];
        }
        "forge" | "neoforge" => {
            let full = if def.loader == "forge" { format!("{}-{}", def.mc_version, def.loader_version) } else { def.loader_version.clone() };
            let (url, file) = if def.loader == "forge" {
                (
                    format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{full}/forge-{full}-installer.jar"),
                    format!("forge-{full}-installer.jar"),
                )
            } else {
                (
                    format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{full}/neoforge-{full}-installer.jar"),
                    format!("neoforge-{full}-installer.jar"),
                )
            };
            let installer = root.join("cache").join("installers").join(&file);
            download::fetch_all(http, vec![Dl { url, path: installer.clone(), sha1: None, size: None }], |_, _| {}).await?;
            let java = javaw.with_file_name("java.exe");
            let (sd2, inst2) = (sd.clone(), installer.clone());
            report("loader", 0, 1, "Installer läuft …");
            tauri::async_runtime::spawn_blocking(move || {
                let mut cmd = std::process::Command::new(&java);
                cmd.arg("-jar").arg(&inst2).arg("--installServer").arg(&sd2).current_dir(&sd2);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000);
                }
                let out = cmd.output().map_err(|e| format!("Installer konnte nicht starten: {e}"))?;
                if out.status.success() {
                    Ok(())
                } else {
                    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
                    Err(format!("Server-Installer fehlgeschlagen: {}", text.lines().rev().take(4).collect::<Vec<_>>().join(" | ")))
                }
            })
            .await
            .map_err(|e| e.to_string())??;
            let _ = std::fs::remove_file(sd.join(format!("{file}.log")));
            def.launch = forge_launch(&sd).ok_or("Startdatei des Servers nicht gefunden")?;
        }
        other => return Err(format!("{other} wird für Server nicht unterstützt (Fabric, Forge, NeoForge).")),
    }

    // Grundeinstellungen beim ersten Mal
    let props = sd.join("server.properties");
    if !props.exists() {
        let mut p = std::collections::BTreeMap::new();
        p.insert("server-port".to_string(), def.port.to_string());
        p.insert("motd".to_string(), def.name.clone());
        p.insert("max-players".to_string(), "10".to_string());
        super::write_properties(&props, &p)?;
    }
    if accept_eula {
        std::fs::write(sd.join("eula.txt"), "# Zugestimmt in Multi Link (https://aka.ms/MinecraftEULA)\neula=true\n").map_err(|e| e.to_string())?;
    }
    def.installed = true;
    save(root, def)?;
    report("ready", 1, 1, "");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_startbefehl() {
        let d = std::env::temp_dir().join(format!("ml-forge-{}", std::process::id()));
        let lib = d.join("libraries").join("net").join("neoforged").join("neoforge").join("21.1.77");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("win_args.txt"), "x").unwrap();
        std::fs::write(d.join("user_jvm_args.txt"), "").unwrap();
        assert_eq!(
            forge_launch(&d).unwrap(),
            vec!["@user_jvm_args.txt", "@libraries/net/neoforged/neoforge/21.1.77/win_args.txt", "nogui"]
        );
        let _ = std::fs::remove_dir_all(d);
    }

    /// Manuell (Internet): echter Fabric-Server, startet bis „Done“
    #[test]
    #[ignore]
    fn echter_server() {
        let loader = std::env::var("ML_LOADER").unwrap_or("fabric".into());
        let root = std::env::temp_dir().join("ml-srv-test");
        let http = reqwest::Client::builder().user_agent("MultiLink-Test").build().unwrap();
        let mut def = ServerDef { id: format!("t-{loader}"), name: "Test".into(), mc_version: std::env::var("ML_MC").unwrap_or("1.21.4".into()), loader, port: 25599, ..Default::default() };
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let rep = |s: &str, d: usize, t: usize, m: &str| if d == t || d == 0 { println!("{s} {d}/{t} {m}") };
        rt.block_on(install(&http, &root, &mut def, true, &rep)).expect("Installation");
        let javaw = java::exe(&root, &def.java_component, true);
        let mut child = std::process::Command::new(javaw)
            .arg("-Xmx2G")
            .args(&def.launch)
            .current_dir(dir(&root, &def.id))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        // stdout leeren, sonst blockiert der Server irgendwann
        let out = child.stdout.take().unwrap();
        std::thread::spawn(move || { let _ = std::io::copy(&mut std::io::BufReader::new(out), &mut std::io::sink()); });
        let log = dir(&root, &def.id).join("logs").join("latest.log");
        let start = std::time::Instant::now();
        let mut ok = false;
        while start.elapsed().as_secs() < 300 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let fresh = std::fs::metadata(&log).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().map(|e| e.as_secs() < 400).unwrap_or(false));
            if fresh && std::fs::read_to_string(&log).is_ok_and(|t| t.contains("Done (")) {
                ok = true;
                println!("Server meldet Done");
                let _ = writeln!(child.stdin.as_mut().unwrap(), "stop");
                break;
            }
        }
        let _ = child.wait();
        assert!(ok, "Server kam nicht bis Done");
    }
}
