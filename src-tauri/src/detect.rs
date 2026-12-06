//! Findet installierte Spiele (Steam, Epic, Windows-Programmliste) und startet sie.

use crate::db::Installed;
use crate::games::GAMES;
use crate::settings::Settings;
use std::path::{Path, PathBuf};

#[cfg(windows)]
fn steam_path() -> Option<PathBuf> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").ok()?;
    let p: String = key.get_value("SteamPath").ok()?;
    Some(PathBuf::from(p))
}

#[cfg(not(windows))]
fn steam_path() -> Option<PathBuf> {
    None
}

/// Liest alle Steam-Bibliotheksordner aus libraryfolders.vdf.
fn steam_libraries(steam: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam.to_path_buf()];
    let vdf = steam.join("steamapps").join("libraryfolders.vdf");
    if let Ok(text) = std::fs::read_to_string(vdf) {
        libs.extend(parse_vdf_paths(&text));
    }
    libs.sort();
    libs.dedup();
    libs
}

fn parse_vdf_paths(text: &str) -> Vec<PathBuf> {
    text.lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('"').collect();
            // Zeile: "path"		"D:\\SteamLibrary"
            if parts.len() >= 4 && parts[1].eq_ignore_ascii_case("path") {
                Some(PathBuf::from(parts[3].replace("\\\\", "\\")))
            } else {
                None
            }
        })
        .collect()
}

#[cfg(windows)]
fn uninstall_entries() -> Vec<(String, String)> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let roots = [
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ];
    let mut out = vec![];
    for (hive, path) in roots {
        let Ok(key) = RegKey::predef(hive).open_subkey(path) else { continue };
        for name in key.enum_keys().flatten() {
            let Ok(sub) = key.open_subkey(&name) else { continue };
            let display: String = sub.get_value("DisplayName").unwrap_or_default();
            if display.is_empty() {
                continue;
            }
            // DisplayIcon zeigt oft direkt auf die Spiel-EXE
            let icon: String = sub.get_value("DisplayIcon").unwrap_or_default();
            let location: String = sub.get_value("InstallLocation").unwrap_or_default();
            let exe = icon.split(',').next().unwrap_or("").trim_matches('"').to_string();
            let launch = if exe.to_lowercase().ends_with(".exe") && Path::new(&exe).exists() {
                exe
            } else {
                location
            };
            out.push((display, launch));
        }
    }
    out
}

#[cfg(not(windows))]
fn uninstall_entries() -> Vec<(String, String)> {
    vec![]
}

/// Epic-Manifeste: (Anzeigename, Start-URL)
fn epic_entries() -> Vec<(String, String)> {
    let dir = Path::new("C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests");
    let Ok(read) = std::fs::read_dir(dir) else { return vec![] };
    read.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| {
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok()?;
            let name = v["DisplayName"].as_str()?.to_string();
            let app = v["AppName"].as_str()?.to_string();
            Some((name, format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true")))
        })
        .collect()
}

pub fn scan(settings: &Settings) -> Vec<Installed> {
    let steam = steam_path();
    let libs = steam.as_deref().map(steam_libraries).unwrap_or_default();
    let uninstall = uninstall_entries();
    let epic = epic_entries();
    let mut found = vec![];

    for g in GAMES {
        // 1. Manuell hinterlegter Pfad
        if let Some(p) = settings.game_paths.get(g.id).filter(|p| !p.is_empty()) {
            found.push(Installed { game: g.id.into(), source: "manual".into(), launch: p.clone() });
            continue;
        }
        // 2. Steam
        if let Some(appid) = g.steam_appid {
            let manifest = format!("appmanifest_{appid}.acf");
            if libs.iter().any(|l| l.join("steamapps").join(&manifest).exists()) {
                found.push(Installed {
                    game: g.id.into(),
                    source: "Steam".into(),
                    launch: format!("steam://rungameid/{appid}"),
                });
                continue;
            }
        }
        // 3. Epic
        if let Some((_, url)) = epic
            .iter()
            .find(|(n, _)| g.uninstall.iter().any(|m| n.to_lowercase().contains(&m.to_lowercase())))
        {
            found.push(Installed { game: g.id.into(), source: "Epic".into(), launch: url.clone() });
            continue;
        }
        // 4. Windows-Programmliste (Wargaming, EA, Ubisoft, Battle.net ...)
        if let Some((name, launch)) = uninstall.iter().find(|(n, _)| {
            g.uninstall.iter().any(|m| n.to_lowercase().contains(&m.to_lowercase()))
        }) {
            let source = if name.to_lowercase().contains("world of tanks") { "Wargaming" } else { "Windows" };
            found.push(Installed { game: g.id.into(), source: source.into(), launch: launch.clone() });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vdf_pfade_werden_gelesen() {
        let text = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}";
        let p = parse_vdf_paths(text);
        assert_eq!(p, vec![PathBuf::from("C:\\Program Files (x86)\\Steam"), PathBuf::from("D:\\SteamLibrary")]);
    }
}
