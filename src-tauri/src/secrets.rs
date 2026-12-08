//! API-Schlüssel und Anmelde-Token im Windows-Anmeldeinformationsspeicher (Credential Manager).

const SERVICE: &str = "MultiLink";

/// Namen der Geheimnisse, die die Oberfläche setzen darf.
pub const NAMES: &[&str] = &["bungie_api_key", "wargaming_app_id", "steam_api_key", "bungie_client_secret", "curseforge_api_key"];

pub fn set(name: &str, value: &str) -> Result<(), String> {
    if !NAMES.contains(&name) {
        return Err(format!("Unbekannter Schlüssel: {name}"));
    }
    set_raw(name, value)
}

/// Ohne Namensprüfung – nur für interne Werte wie Anmelde-Token.
pub fn set_raw(name: &str, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, name).map_err(|e| e.to_string())?;
    if value.trim().is_empty() {
        let _ = entry.delete_credential();
        return Ok(());
    }
    entry.set_password(value.trim()).map_err(|e| e.to_string())
}

pub fn get(name: &str) -> Option<String> {
    keyring::Entry::new(SERVICE, name)
        .ok()?
        .get_password()
        .ok()
        .filter(|s| !s.is_empty())
}
