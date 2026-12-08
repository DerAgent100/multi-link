//! Modloader: Fabric, Quilt (fertiges Versions-JSON) sowie Forge und NeoForge
//! (offizieller Installer im Hintergrund).

use super::download::{self, Dl};
use super::versions;
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const LOADERS: &[&str] = &["vanilla", "fabric", "quilt", "forge", "neoforge"];

const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge/";
const NEO_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge/";

/// Verfügbare Loader-Versionen für eine Minecraft-Version, neueste zuerst.
pub async fn list(http: &reqwest::Client, loader: &str, mc: &str) -> Result<Vec<String>, String> {
    match loader {
        "fabric" => {
            let v: Value = download::get_json(http, &format!("https://meta.fabricmc.net/v2/versions/loader/{mc}")).await?;
            Ok(v.as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e["loader"]["version"].as_str().map(str::to_string))
                .collect())
        }
        "quilt" => {
            let v: Value = download::get_json(http, &format!("https://meta.quiltmc.org/v3/versions/loader/{mc}")).await?;
            Ok(v.as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e["loader"]["version"].as_str().map(str::to_string))
                .filter(|s| !s.contains("beta"))
                .collect())
        }
        "forge" => {
            let xml = download::get_text(http, &format!("{FORGE_MAVEN}maven-metadata.xml")).await?;
            let prefix = format!("{mc}-");
            let mut out: Vec<String> = xml_versions(&xml)
                .into_iter()
                .filter_map(|v| v.strip_prefix(&prefix).map(str::to_string))
                .collect();
            out.reverse();
            Ok(out)
        }
        "neoforge" => {
            let v: Value = download::get_json(
                http,
                "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge",
            )
            .await?;
            let prefix = neo_prefix(mc);
            let mut out: Vec<String> = v["versions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|s| s.starts_with(&prefix) && !s.contains("beta"))
                .map(str::to_string)
                .collect();
            out.reverse();
            Ok(out)
        }
        _ => Ok(vec![]),
    }
}

/// `1.21.1` → `21.1.`, `1.21` → `21.0.`, `26.1` (neue Jahreszählung) → `26.1.`
pub fn neo_prefix(mc: &str) -> String {
    match mc.strip_prefix("1.") {
        Some(rest) => {
            let mut p = rest.split('.');
            let minor = p.next().unwrap_or("0");
            let patch = p.next().unwrap_or("0");
            format!("{minor}.{patch}.")
        }
        None => format!("{mc}."),
    }
}

fn xml_versions(xml: &str) -> Vec<String> {
    xml.split("<version>")
        .skip(1)
        .filter_map(|s| s.split_once("</version>").map(|(v, _)| v.trim().to_string()))
        .collect()
}

/// Loader installieren; liefert die Versions-ID, mit der gestartet wird.
/// `java` wird nur für Forge/NeoForge gebraucht (Installer).
pub async fn install(
    http: &reqwest::Client,
    root: &Path,
    mc: &str,
    loader: &str,
    loader_version: &str,
    java: Option<&Path>,
) -> Result<String, String> {
    match loader {
        "vanilla" | "" => Ok(mc.to_string()),
        "fabric" | "quilt" => {
            let url = if loader == "fabric" {
                format!("https://meta.fabricmc.net/v2/versions/loader/{mc}/{loader_version}/profile/json")
            } else {
                format!("https://meta.quiltmc.org/v3/versions/loader/{mc}/{loader_version}/profile/json")
            };
            let v: Value = download::get_json(http, &url).await?;
            let id = v["id"].as_str().ok_or("Loader-Profil ohne ID")?.to_string();
            let path = versions::json_path(root, &id);
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
            Ok(id)
        }
        "forge" | "neoforge" => {
            let full = if loader == "forge" { format!("{mc}-{loader_version}") } else { loader_version.to_string() };
            let (url, file) = if loader == "forge" {
                (format!("{FORGE_MAVEN}{full}/forge-{full}-installer.jar"), format!("forge-{full}-installer.jar"))
            } else {
                (format!("{NEO_MAVEN}{full}/neoforge-{full}-installer.jar"), format!("neoforge-{full}-installer.jar"))
            };
            let installer = root.join("cache").join("installers").join(file);
            download::fetch_all(http, vec![Dl { url, path: installer.clone(), sha1: None, size: None }], |_, _| {}).await?;
            let id = installer_version_id(&installer)?;
            if versions::read_json(root, &id).is_some() {
                return Ok(id);
            }
            let java = java.ok_or("Für den Installer wird Java gebraucht")?;
            run_installer(root, &installer, java).await?;
            if versions::read_json(root, &id).is_none() {
                return Err(format!("{loader}-Installer lief durch, aber Version {id} fehlt"));
            }
            Ok(id)
        }
        other => Err(format!("Unbekannter Loader: {other}")),
    }
}

/// Versions-ID aus dem Installer lesen (`version.json` → `id`).
fn installer_version_id(jar: &Path) -> Result<String, String> {
    let f = std::fs::File::open(jar).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Installer beschädigt: {e}"))?;
    let mut text = String::new();
    if let Ok(mut e) = z.by_name("version.json") {
        e.read_to_string(&mut text).map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        return v["id"].as_str().map(str::to_string).ok_or("version.json ohne ID".into());
    }
    // sehr alte Installer: install_profile.json → versionInfo.id
    let mut e = z.by_name("install_profile.json").map_err(|_| "Installer ohne Versionsangabe".to_string())?;
    e.read_to_string(&mut text).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    v["versionInfo"]["id"].as_str().map(str::to_string).ok_or("Installer ohne Versions-ID".into())
}

async fn run_installer(root: &Path, installer: &Path, javaw: &Path) -> Result<(), String> {
    // Der Installer erwartet eine launcher_profiles.json im Zielordner
    let profiles = root.join("launcher_profiles.json");
    if !profiles.exists() {
        std::fs::write(&profiles, r#"{"profiles":{}}"#).map_err(|e| e.to_string())?;
    }
    let java: PathBuf = javaw.with_file_name("java.exe");
    let java = if java.exists() { java } else { javaw.to_path_buf() };
    let (root, installer) = (root.to_path_buf(), installer.to_path_buf());
    tauri::async_runtime::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(&java);
        cmd.arg("-jar").arg(&installer).arg("--installClient").arg(&root).current_dir(&root);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // kein Konsolenfenster
        }
        let out = cmd.output().map_err(|e| format!("Installer konnte nicht starten: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
            let tail: Vec<&str> = text.lines().rev().take(6).collect();
            Err(format!("Installer fehlgeschlagen: {}", tail.into_iter().rev().collect::<Vec<_>>().join(" | ")))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_praefix() {
        assert_eq!(neo_prefix("1.21.1"), "21.1.");
        assert_eq!(neo_prefix("1.21"), "21.0.");
        assert_eq!(neo_prefix("1.20.4"), "20.4.");
        assert_eq!(neo_prefix("26.1"), "26.1.");
    }

    #[test]
    fn forge_xml() {
        let xml = "<metadata><versioning><versions><version>1.20.1-47.3.0</version><version>1.21.1-52.0.1</version></versions></versioning></metadata>";
        assert_eq!(xml_versions(xml), vec!["1.20.1-47.3.0", "1.21.1-52.0.1"]);
    }
}
