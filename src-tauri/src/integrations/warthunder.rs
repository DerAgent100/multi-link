//! War Thunder: lokale Schnittstelle auf localhost:8111, die das Spiel selbst anbietet.

use crate::state::AppState;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone, Default)]
pub struct WtLive {
    pub valid: bool,
    pub vehicle: String,
    pub speed_kmh: Option<f64>,
    pub altitude_m: Option<f64>,
    pub throttle: Option<f64>,
}

fn num(v: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|k| v[*k].as_f64())
}

pub fn parse(state: &Value, ind: &Value) -> WtLive {
    let valid = state["valid"].as_bool().unwrap_or(false) || ind["valid"].as_bool().unwrap_or(false);
    WtLive {
        valid,
        vehicle: ind["type"].as_str().unwrap_or_default().to_string(),
        speed_kmh: num(state, &["TAS, km/h", "IAS, km/h"]).or_else(|| num(ind, &["speed"])),
        altitude_m: num(state, &["H, m"]),
        throttle: num(state, &["throttle 1, %"]),
    }
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(400))
            .build()
            .unwrap_or_default();
        loop {
            let running = app.state::<AppState>().live().running;
            if running.as_deref() != Some("warthunder") {
                tokio_sleep(2000).await;
                continue;
            }
            let state = fetch(&client, "http://127.0.0.1:8111/state").await;
            let ind = fetch(&client, "http://127.0.0.1:8111/indicators").await;
            let live = parse(&state, &ind);
            let _ = app.emit("wt-live", live);
            tokio_sleep(500).await;
        }
    });
}

async fn fetch(client: &reqwest::Client, url: &str) -> Value {
    match client.get(url).send().await {
        Ok(r) => r.json().await.unwrap_or(Value::Null),
        Err(_) => Value::Null,
    }
}

async fn tokio_sleep(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flugdaten_werden_gelesen() {
        let s = json!({"valid": true, "TAS, km/h": 612.0, "H, m": 2140.0});
        let i = json!({"valid": true, "type": "spitfire_mk1"});
        let l = parse(&s, &i);
        assert!(l.valid);
        assert_eq!(l.speed_kmh, Some(612.0));
        assert_eq!(l.altitude_m, Some(2140.0));
        assert_eq!(l.vehicle, "spitfire_mk1");
    }

    #[test]
    fn ohne_spiel_ungueltig() {
        let l = parse(&Value::Null, &Value::Null);
        assert!(!l.valid);
    }
}
