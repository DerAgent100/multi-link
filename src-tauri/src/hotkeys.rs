use crate::{overlay, state::AppState};
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let action = app
                .state::<AppState>()
                .shortcuts
                .lock()
                .unwrap()
                .get(&shortcut.id())
                .cloned();
            match action.as_deref() {
                Some("overlay") => overlay::toggle(app),
                Some("edit") => overlay::toggle_edit(app),
                Some("inventory") => overlay::toggle_invpanel(app),
                _ => {}
            }
        })
        .build()
}

/// Meldet die Hotkeys aus den Einstellungen (neu) an. Gibt Fehlermeldungen zurück.
pub fn register_from_settings(app: &AppHandle) -> Vec<String> {
    let st = app.state::<AppState>();
    let s = st.settings();
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut map = st.shortcuts.lock().unwrap();
    map.clear();
    let mut errors = vec![];
    for (keys, action) in [(s.overlay_hotkey, "overlay"), (s.overlay_edit_hotkey, "edit"), (s.inventory_hotkey, "inventory")] {
        if keys.trim().is_empty() {
            continue;
        }
        match keys.parse::<Shortcut>() {
            Ok(sc) => match gs.register(sc) {
                Ok(()) => {
                    map.insert(sc.id(), action.to_string());
                }
                Err(e) => errors.push(format!("{keys}: {e}")),
            },
            Err(e) => errors.push(format!("{keys}: {e}")),
        }
    }
    errors
}
