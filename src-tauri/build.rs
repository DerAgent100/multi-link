/// Bungie- und Microsoft-Zugangsdaten werden beim Bauen eingesetzt – nie im Quellcode gespeichert.
/// Quelle: Umgebungsvariablen (GitHub Actions) oder die lokale Datei `.env` im Projektordner.
fn main() {
    const KEYS: [&str; 4] = ["BUNGIE_API_KEY", "BUNGIE_CLIENT_ID", "BUNGIE_CLIENT_SECRET", "MC_CLIENT_ID"];
    println!("cargo:rerun-if-changed=../.env");
    for k in KEYS {
        println!("cargo:rerun-if-env-changed={k}");
    }
    if let Ok(text) = std::fs::read_to_string("../.env") {
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim().trim_matches('"'));
            if KEYS.contains(&k) && std::env::var(k).is_err() && !v.is_empty() {
                println!("cargo:rustc-env={k}={v}");
            }
        }
    }
    tauri_build::build()
}
