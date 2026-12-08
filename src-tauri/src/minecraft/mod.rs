//! Minecraft-Launcher: Versionen, Java, Modloader, Instanzen, Microsoft-Konten,
//! Start mit Live-Log und Absturz-Hilfe.

pub mod auth;
pub mod commands;
pub mod content;
pub mod crash;
pub mod curseforge;
pub mod deps;
pub mod download;
pub mod instances;
pub mod import;
pub mod java;
pub mod launch;
pub mod loaders;
pub mod modpacks;
pub mod modrinth;
pub mod official;
pub mod server;
pub mod srv_commands;
pub mod versions;

use crate::settings::Settings;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;

/// Höchstens so viele Log-Zeilen pro Instanz im Speicher.
pub const LOG_LINES: usize = 5000;

pub struct Running {
    pub pid: u32,
    pub started: i64,
}

pub struct McState {
    /// Eigener HTTP-Client ohne Gesamt-Zeitlimit (große Downloads)
    pub http: reqwest::Client,
    pub running: Mutex<HashMap<String, Running>>,
    pub logs: Mutex<HashMap<String, VecDeque<String>>>,
    /// Nur eine Installation gleichzeitig (gemeinsame Bibliotheken/Assets)
    pub install_lock: tokio::sync::Mutex<()>,
    /// Minecraft-Zugangstoken pro Konto: (Token, gültig bis)
    pub tokens: Mutex<HashMap<String, (String, i64)>>,
    /// Laufende Geräte-Anmeldung abbrechen
    pub login_cancel: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    /// Instanzen, deren Start über den offiziellen Launcher gerade erwartet wird
    pub watching: Mutex<HashSet<String>>,
    /// Zuletzt gefundene Updates je Ziel (zum Einspielen)
    pub updates: Mutex<HashMap<String, Vec<content::Update>>>,
    pub servers: server::ServerState,
}

impl Default for McState {
    fn default() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("MultiLink/", env!("CARGO_PKG_VERSION"), " (Minecraft-Launcher)"))
            .connect_timeout(std::time::Duration::from_secs(15))
            .read_timeout(std::time::Duration::from_secs(60))
            .build()
            .expect("HTTP-Client");
        Self {
            http,
            running: Mutex::new(HashMap::new()),
            logs: Mutex::new(HashMap::new()),
            install_lock: tokio::sync::Mutex::new(()),
            tokens: Mutex::new(HashMap::new()),
            login_cancel: Mutex::new(None),
            watching: Mutex::new(HashSet::new()),
            updates: Mutex::new(HashMap::new()),
            servers: Default::default(),
        }
    }
}

impl McState {
    pub fn any_running(&self) -> bool {
        !self.running.lock().unwrap().is_empty()
    }

    pub fn push_log(&self, id: &str, line: String) {
        let mut logs = self.logs.lock().unwrap();
        let buf = logs.entry(id.to_string()).or_default();
        if buf.len() >= LOG_LINES {
            buf.pop_front();
        }
        buf.push_back(line);
    }
}

/// Wurzelordner für alles rund um Minecraft (Versionen, Bibliotheken, Assets, Java, Instanzen).
pub fn root(settings: &Settings) -> PathBuf {
    if !settings.mc_dir.trim().is_empty() {
        return PathBuf::from(settings.mc_dir.trim());
    }
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("MultiLink").join("minecraft")
}
