//! Benachrichtigungen: im Spiel als Overlay-Hinweis, sonst als Windows-Benachrichtigung.

use crate::state::AppState;
use serde_json::json;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub fn send(app: &AppHandle, title: &str, body: &str) {
    let st = app.state::<AppState>();
    let in_game = st.live().running.is_some() && st.overlay_visible.load(Ordering::SeqCst);
    if in_game && st.settings().notify_in_overlay {
        let _ = app.emit_to("overlay", "overlay-toast", json!({"title": title, "body": body}));
        return;
    }
    let _ = app.notification().builder().title(title).body(body).show();
}
