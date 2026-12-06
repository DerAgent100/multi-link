//! Destiny-Inventar-Manager: Anmeldung, Manifest, Inventar, Aktionen, Loadouts,
//! Wunschlisten, Optimierer, Fortschritt, Händler, Farming und Destiny 1.

pub mod actions;
pub mod api;
pub mod auth;
pub mod commands;
pub mod d1;
pub mod dim_import;
pub mod farming;
pub mod inventory;
pub mod manifest;
pub mod optimizer;
pub mod progress;
pub mod store;
pub mod vendors;
pub mod wishlist;

use std::sync::{Arc, Mutex, RwLock};

#[derive(Default)]
pub struct DestinyState {
    /// Erwarteter `state`-Wert der laufenden Anmeldung (Schutz vor fremden Rücksprüngen)
    pub pending_state: Mutex<Option<String>>,
    /// Verhindert gleichzeitiges Erneuern des Tokens
    pub token_lock: tokio::sync::Mutex<()>,
    /// Zeitpunkt der letzten Aktion (Bungie drosselt Verschiebungen)
    pub action_lock: tokio::sync::Mutex<Option<std::time::Instant>>,
    pub manifest_d2: RwLock<Option<Arc<manifest::Manifest>>>,
    pub manifest_d1: RwLock<Option<Arc<manifest::Manifest>>>,
    /// Verhindert doppeltes Herunterladen
    pub manifest_lock: tokio::sync::Mutex<()>,
    pub inventory: RwLock<Option<inventory::Inventory>>,
    pub inventory_d1: RwLock<Option<inventory::Inventory>>,
    pub wishlist: RwLock<wishlist::Wishlist>,
    /// Client-ID aus den Einstellungen (falls nicht beim Bauen eingesetzt)
    pub client_id_setting: RwLock<String>,
    /// Letzte rohe Profilantwort (für Fortschritt) und Mitgliedschaften
    pub last_profile: RwLock<Option<serde_json::Value>>,
    pub memberships: RwLock<Option<serde_json::Value>>,
}

impl DestinyState {
    pub fn manifest(&self, d1: bool) -> Option<Arc<manifest::Manifest>> {
        if d1 { self.manifest_d1.read().unwrap().clone() } else { self.manifest_d2.read().unwrap().clone() }
    }
}

/// Bekannte Fächer (Destiny 2)
pub mod buckets {
    pub const KINETIC: u32 = 1498876634;
    pub const ENERGY: u32 = 2465295065;
    pub const POWER: u32 = 953998645;
    pub const HELMET: u32 = 3448274439;
    pub const GAUNTLETS: u32 = 3551918588;
    pub const CHEST: u32 = 14239492;
    pub const LEGS: u32 = 20886954;
    pub const CLASS_ITEM: u32 = 1585787867;
    pub const GHOST: u32 = 4023194814;
    pub const VEHICLE: u32 = 2025709351;
    pub const SHIP: u32 = 284967655;
    pub const SUBCLASS: u32 = 3284755031;
    pub const ENGRAMS: u32 = 375726501;
    pub const POSTMASTER: u32 = 215593132;
    pub const VAULT: u32 = 138197802;

    pub const WEAPONS: [u32; 3] = [KINETIC, ENERGY, POWER];
    pub const ARMOR: [u32; 5] = [HELMET, GAUNTLETS, CHEST, LEGS, CLASS_ITEM];
    /// Reihenfolge der Anzeige
    pub const ORDER: [u32; 13] = [SUBCLASS, KINETIC, ENERGY, POWER, HELMET, GAUNTLETS, CHEST, LEGS, CLASS_ITEM, GHOST, VEHICLE, SHIP, ENGRAMS];
    /// Plätze pro Charakter-Fach (inkl. ausgerüstetem Item)
    pub const CHAR_CAPACITY: usize = 10;
    pub const VAULT_CAPACITY: usize = 700;
}

/// Armor-3.0-Werte (0–200): Waffen, Gesundheit, Klasse, Granate, Super, Nahkampf
pub const ARMOR_STATS: [u32; 6] = [2996146975, 392767087, 1943323491, 1735777505, 144602215, 4244567218];
