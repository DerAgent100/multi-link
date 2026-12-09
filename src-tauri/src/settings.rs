use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Position und Sichtbarkeit eines Overlay-Widgets (Pixel relativ zum Bildschirm).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetPos {
    pub x: f64,
    pub y: f64,
    pub visible: bool,
}

impl Default for WidgetPos {
    fn default() -> Self {
        Self { x: 20.0, y: 20.0, visible: true }
    }
}

/// Alle Einstellungen der App. Wird als JSON in der SQLite-Datenbank gespeichert.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct McAccount {
    pub uuid: String,
    pub name: String,
}

/// API-Schlüssel liegen NICHT hier, sondern im Windows-Anmeldeinformationsspeicher.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    pub setup_done: bool,
    pub autostart: bool,
    pub close_to_tray: bool,
    /// Leer = alle Spiele aktiv
    pub enabled_games: Vec<String>,
    /// Manuell hinterlegte Startdatei pro Spiel
    pub game_paths: HashMap<String, String>,
    /// Startoptionen pro Spiel (werden beim Start über Multi Link übergeben)
    pub launch_options: HashMap<String, String>,
    /// "auto" | "hotkey" | "off" pro Spiel
    pub overlay_mode: HashMap<String, String>,
    pub overlay_hotkey: String,
    pub overlay_edit_hotkey: String,
    pub overlay_widgets: HashMap<String, WidgetPos>,
    /// 0 = unbegrenzt
    pub history_days: u32,
    pub bungie_name: String,
    pub d1_name: String,
    /// 1 = Xbox, 2 = PlayStation
    pub d1_platform: u8,
    pub wot_nickname: String,
    pub wot_region: String,
    /// Über den Wargaming-Login angemeldetes Konto (0 = nicht angemeldet)
    pub wot_account_id: i64,
    pub wot_token_expires: i64,
    pub steam_id: String,
    pub discord_enabled: bool,
    pub discord_app_id: String,
    pub notify_friend_online: bool,
    pub notify_news: bool,
    pub notify_in_overlay: bool,
    pub presentmon_path: String,
    pub vrchat_osc: bool,
    // ---- Destiny-Inventar ----
    /// OAuth-Client-ID, falls nicht beim Bauen eingesetzt (eigene Bungie-App)
    pub bungie_client_id: String,
    /// "column" (zweite Spalte) oder "flyout" (Ausklapp-Menü)
    pub destiny_nav: String,
    pub destiny_nav_pinned: bool,
    /// Minecraft: Speicherort (leer = %APPDATA%\MultiLink\minecraft)
    pub mc_dir: String,
    /// Minecraft: Standard-Arbeitsspeicher für neue Instanzen (MB)
    pub mc_ram_mb: u32,
    /// Minecraft: Azure-App-ID (öffentlicher Client) für die Microsoft-Anmeldung
    pub mc_client_id: String,
    /// Minecraft: angemeldete Konten (Token liegen im Windows-Anmeldeinformationsspeicher)
    pub mc_accounts: Vec<McAccount>,
    pub mc_active_account: String,
    /// Minecraft: Multi Link beim Spielstart in den Infobereich schicken
    pub mc_hide_on_launch: bool,
    /// Minecraft-Startart: auto | official (offizieller Launcher) | multilink (eigene Anmeldung)
    pub mc_launch_via: String,
    /// "columns" (wie DIM) oder "buckets" (Fach für Fach)
    pub destiny_view: String,
    pub destiny_farming: bool,
    pub inventory_hotkey: String,
    pub wishlist_urls: Vec<String>,
    /// Zuletzt gewählte Destiny-Version: 1 oder 2
    pub destiny_version: u8,
    /// Grafikbeschleunigung der Oberfläche (WebView2). Aus = weniger RAM, CPU zeichnet.
    pub hardware_acceleration: bool,
}

pub const VOLTRON: &str = "https://raw.githubusercontent.com/48klocs/dim-wish-list-sources/master/voltron.txt";

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "de".into(),
            setup_done: false,
            autostart: true,
            close_to_tray: true,
            enabled_games: vec![],
            game_paths: HashMap::new(),
            launch_options: HashMap::new(),
            overlay_mode: HashMap::new(),
            overlay_hotkey: "Ctrl+Shift+O".into(),
            overlay_edit_hotkey: "Ctrl+Shift+E".into(),
            overlay_widgets: HashMap::new(),
            history_days: 365,
            bungie_name: String::new(),
            d1_name: String::new(),
            d1_platform: 2,
            wot_nickname: String::new(),
            wot_region: "eu".into(),
            wot_account_id: 0,
            wot_token_expires: 0,
            steam_id: String::new(),
            discord_enabled: true,
            discord_app_id: String::new(),
            notify_friend_online: true,
            notify_news: true,
            notify_in_overlay: true,
            presentmon_path: String::new(),
            vrchat_osc: true,
            bungie_client_id: String::new(),
            destiny_nav: "column".into(),
            destiny_nav_pinned: false,
            mc_dir: String::new(),
            mc_ram_mb: 4096,
            mc_client_id: String::new(),
            mc_accounts: vec![],
            mc_active_account: String::new(),
            mc_hide_on_launch: true,
            mc_launch_via: "auto".into(),
            destiny_view: "columns".into(),
            destiny_farming: false,
            inventory_hotkey: "Ctrl+Shift+I".into(),
            wishlist_urls: vec![VOLTRON.into()],
            destiny_version: 2,
            hardware_acceleration: true,
        }
    }
}

impl Settings {
    pub fn game_enabled(&self, id: &str) -> bool {
        self.enabled_games.is_empty() || self.enabled_games.iter().any(|g| g == id)
    }

    pub fn overlay_mode_for(&self, id: &str) -> String {
        self.overlay_mode.get(id).cloned().unwrap_or_else(|| "auto".into())
    }
}
