use crate::{db, destiny::DestinyState, minecraft::McState, integrations::vrchat::VrcState, settings::Settings};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

#[derive(Clone, Default, Serialize)]
pub struct Live {
    pub running: Option<String>,
    pub since: i64,
}

#[derive(Clone, Default, Serialize)]
pub struct SteamFriend {
    pub steamid: String,
    pub name: String,
    pub avatar: String,
    pub online: bool,
    pub state: i64,
    pub game: String,
}

pub struct AppState {
    pub db: Mutex<Connection>,
    pub db_path: PathBuf,
    pub settings: RwLock<Settings>,
    pub live: RwLock<Live>,
    pub http: reqwest::Client,
    pub vrc: Arc<VrcState>,
    pub steam_friends: RwLock<Vec<SteamFriend>>,
    pub overlay_visible: AtomicBool,
    pub overlay_edit: AtomicBool,
    /// Manuelle Überschreibung der Overlay-Sichtbarkeit bis zum nächsten Spielwechsel
    pub overlay_manual: Mutex<Option<bool>>,
    pub shortcuts: Mutex<HashMap<u32, String>>,
    pub destiny: Arc<DestinyState>,
    pub mc: Arc<McState>,
}

impl AppState {
    pub fn init() -> anyhow::Result<Self> {
        let dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("MultiLink");
        std::fs::create_dir_all(&dir)?;
        let db_path = dir.join("multilink.db");
        let conn = db::open(&db_path)?;
        let settings = db::load_settings(&conn);
        db::cleanup(&conn, settings.history_days);

        let http = reqwest::Client::builder()
            .user_agent(concat!("MultiLink/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(15))
            .build()?;

        let destiny = Arc::new(DestinyState::default());
        *destiny.client_id_setting.write().unwrap() = settings.bungie_client_id.clone();
        Ok(Self {
            db: Mutex::new(conn),
            db_path,
            settings: RwLock::new(settings),
            live: RwLock::new(Live::default()),
            http,
            vrc: Arc::new(VrcState::default()),
            steam_friends: RwLock::new(vec![]),
            overlay_visible: AtomicBool::new(false),
            overlay_edit: AtomicBool::new(false),
            overlay_manual: Mutex::new(None),
            shortcuts: Mutex::new(HashMap::new()),
            destiny,
            mc: Arc::new(McState::default()),
        })
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }

    pub fn live(&self) -> Live {
        self.live.read().unwrap().clone()
    }

    /// Führt eine Funktion mit der Datenbank aus.
    pub fn with_db<T>(&self, f: impl FnOnce(&Connection) -> T) -> T {
        let c = self.db.lock().unwrap();
        f(&c)
    }
}
